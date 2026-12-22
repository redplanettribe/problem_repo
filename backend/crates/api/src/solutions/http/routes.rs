use axum::extract::rejection::{FormRejection, PathRejection, QueryRejection};
use axum::extract::{Path, Query, State};
use axum::response::Response;
use axum::{Form, Json};
use domain::members::{Member, MemberId};
use domain::problems::{CapReached, PostId, PostKind, PostNumber, PostingCap, Remover};
use domain::solutions::application::{
    self, CheckRefusal, CheckRepositoryError, CheckRequest, CheckedRepository, EditSolutionError,
    EditSolutionRequest, NewProblemRefusal, PostSolutionError, PostSolutionRequest,
    PostWithNewProblemError, PostWithNewProblemRequest, PostedWithNewProblem, ProposalProblem,
    RemoveSolutionError, SayItAddressesError, SayItAddressesRequest, SolutionEdited,
    SolutionPosted, SolutionRefusal, SolutionRemoved, StatementMade, StatementRefusal,
    WithdrawStatementError, WithdrawStatementRequest,
};
use domain::solutions::{CHECK_USABLE_FOR, RepositoryAddress};
use domain::text;
use sqlx::PgPool;
use time::OffsetDateTime;
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;
use uuid::Uuid;

use super::requests::{
    AddressForm, ProposalParams, RepositoryCheckForm, SolutionEditForm, SolutionForm,
    SolutionListParams, TypedSolution,
};
use super::responses::{
    ProblemSolutionsResponse, ProposalResponse, PublicPageSolutionResponse,
    PublicPageSolutionsResponse, SolutionListResponse, SolutionResponse,
    SolutionSearchResultsResponse, SolutionSitemapEntryResponse, SolutionSitemapResponse,
    SolutionSummaryResponse,
};
use super::{
    addressing_outcome, edit_outcome, proposing_outcome, removal_outcome, standalone_routes,
};
use crate::app::AppState;
use crate::http::error::{AppError, ProblemDetails};
use crate::http::pagination::{Page, PageParams, PageRequest};
use crate::http::site_pages;
use crate::images::{image_upload_cap_reached, images_of};
use crate::members::{CONSENT_VERSION, CurrentMember, PgMemberRepository, public_page_member};
use crate::problems::{
    self, CategoryResponse, ListOrder, ListOrderParams, Narrowed, PgTagRepository, PillPressed,
    SearchParams, VoteAction, VoteForm, post_number,
};
use crate::solutions::infrastructure::{
    self, PgRepositoryCheckRepository, PgSolutionRepository, PgSolutionVoteRepository,
    SolutionSearchReadModel,
};

/// The feature's routes, relative to where `app` nests the Problems' routes, with their
/// OpenAPI paths: a **Solution** is proposed for a **Problem**.
pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(check_repository))
        .routes(routes!(proposal))
        .routes(routes!(of_problem, post_solution))
        .routes(routes!(say_it_addresses))
        .routes(routes!(withdraw_statement))
}

/// The routes of a **Solution** on its own, relative to where `app` nests them.
pub fn solution_routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(list))
        .routes(routes!(read))
        .routes(routes!(search))
        .routes(routes!(sitemap))
        .routes(routes!(categories))
        .routes(routes!(edit_solution))
        .routes(routes!(remove_solution))
        .routes(routes!(say_it_addresses_another))
        .routes(routes!(cast_vote))
        .routes(routes!(withdraw_vote))
        .merge(standalone_routes::routes())
}

/// The routes of the Solutions a **Member** posted, relative to where `app` nests them: beside
/// the Members feature's, as those of their **Problems** are (ADR 0021).
pub fn public_page_routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new().routes(routes!(public_page_solutions))
}

/// The number a path names a **Problem** or a **Solution** by, if it is one.
fn number_in_path(number: Result<Path<String>, PathRejection>) -> Option<i64> {
    number.ok().and_then(|Path(number)| post_number(&number))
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
/// a refusal before it counts for nothing, and so does a check that sends the host no request
/// because its limit is spent. There is no public Repository there, a missing one and a private
/// one alike: `repositorio-no-encontrado`. The host could not answer, or was sent no request:
/// `repositorio-sin-respuesta`.
///
/// Then what the Repository is on the site, by its host and the host's numeric id, so a renamed one
/// is recognised by either name. It is a Hidden Solution: `solucion-no-disponible`, its poster told
/// the same. It is a Solution that already addresses this Problem: `ya-atiende&solucion=<n>`, its
/// number. It is one that does not: the cap on saying that a Solution addresses a Problem,
/// `limite-enlazar-minuto`, `limite-enlazar-primer-dia` or `limite-enlazar-diario`, with its wait.
/// It is no Solution yet: the caps on posting one, counted from the Solutions as those on Problems
/// are from the Problems, and apart from them: `limite-sitio`, `limite-minuto`, `limite-primer-dia` or
/// `limite-diario`, each with its wait, so that the Member is told before writing the rest.
///
/// A public Repository is kept for the Member for an hour, and `Location` is the second step,
/// `/problemas/<number>-<slug>/proponer?repositorio=<address>`, the address the host gives the
/// Repository, percent-encoded. Nothing is posted or said yet.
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
    let number = number_in_path(number).ok_or(AppError::NoProblem)?;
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
    let solutions = PgSolutionRepository::new(&state.pool);
    let hosts = &state.repository_hosts;
    let now = OffsetDateTime::now_utc();
    let checked =
        application::check_repository(&members, &checks, &solutions, hosts, request, now).await;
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
            Ok(site_pages::accept_privacy_notice_first())
        }
        Err(CheckRepositoryError::Blocked) => {
            log_blocked_check(member.id());
            blocked(state, number).await
        }
        Err(CheckRepositoryError::NoProblem) => Ok(proposing_outcome::no_problem(number)),
        Err(CheckRepositoryError::Refused { problem, refusal }) => {
            log_check_refusal(member.id(), refusal);
            Ok(proposing_outcome::refused(&problem, refusal))
        }
        Err(CheckRepositoryError::NoMember) => Ok(proposing_outcome::log_in_first(number)),
        Err(CheckRepositoryError::Repository(error)) => Err(error.into()),
    }
}

/// Logs that a **Blocked** **Member's** check was refused: their id alone, as for posting and
/// voting.
pub(super) fn log_blocked_check(member_id: MemberId) {
    tracing::info!(%member_id, "a Blocked Member's check of a Repository was refused");
}

/// Logs that a cap refused a check, if one did.
pub(super) fn log_check_refusal(member_id: MemberId, refusal: CheckRefusal) {
    match refusal {
        CheckRefusal::ChecksUsedUp(_) => {
            tracing::info!(%member_id, "a check of a Repository was refused by its cap");
        }
        CheckRefusal::PostingCapReached(reached) => log_posting_cap(member_id, reached),
        CheckRefusal::StatementCapReached(reached) => log_statement_cap(member_id, reached),
        _ => {}
    }
}

/// Logs that a posting cap refused a **Solution**, at either step, as for a **Problem**.
fn log_posting_cap(member_id: MemberId, reached: CapReached) {
    tracing::info!(%member_id, ?reached, "a Solution was refused by a posting cap");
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
/// found by either path.
///
/// When the Repository is a Solution already, by its host and the host's numeric id, `solution` is
/// that one, with its name and excerpt, and the step offers to say that it addresses this Problem in
/// place of the form. If it already does, `refusal` is `ya-atiende`, and if it is Hidden,
/// `solucion-no-disponible`, with no `solution`.
///
/// A Hidden Problem is a `404`, to the Member who posted it too, since nobody may propose a
/// Solution for it.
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
    let number = number_in_path(number).ok_or(AppError::NoProblem)?;
    let Query(params) = params?;
    let problem = problems::by_number(&state.pool, number, None)
        .await?
        .ok_or(AppError::NoProblem)?;
    let proposal = proposal_of(&state.pool, &member, &params.repository, Some(problem.id)).await?;
    Ok(Json(proposal))
}

/// What the second step shows `member` of the **Repository** at `repository`, beside the
/// **Problem** `problem_id` it is proposed for, if it is proposed for one.
pub(super) async fn proposal_of(
    pool: &PgPool,
    member: &Member,
    repository: &str,
    problem_id: Option<Uuid>,
) -> Result<ProposalResponse, sqlx::Error> {
    let usable_after = OffsetDateTime::now_utc() - CHECK_USABLE_FOR;
    let check = match RepositoryAddress::new(repository) {
        Ok(address) => {
            infrastructure::latest_public_check(pool, member.id(), &address, usable_after).await?
        }
        Err(_) => None,
    };
    let Some(check) = check else {
        return Ok(ProposalResponse::lapsed());
    };
    let solution = infrastructure::proposed_solution(pool, &check, problem_id).await?;
    Ok(ProposalResponse::new(check, solution))
}

/// A logged-in Member posts a Solution for a Problem, the second step of proposing it: the
/// Solution and the statement that it addresses the Problem are stored together.
///
/// The form at `/problemas/<address>/proponer` is a plain HTML form that posts here, so every
/// answer but a malformed or cross-site request, or a number that is not one, is a `303`. The
/// checks run in this order, and the first that fails answers; nothing is stored on a refusal.
/// The first three are the first step's: nobody is logged in, the Member's consent is to an older
/// Privacy notice, the Member is Blocked. No Problem anyone can see has the number, as when it
/// was hidden or removed since the first step: `Location` is `/problemas/<number>`, which renders
/// the `404` page. The Member has no check of the Repository from the last hour that found it
/// public: the block again, `/problemas/<number>-<slug>?error=repositorio-vencido#proponer`. No
/// host is asked, and the Repository's path, licence and numeric id are the check's, whatever
/// the form sent.
///
/// The Repository is a Solution already: if that one addresses this Problem, `Location` is the
/// block with `error=ya-atiende&solucion=<n>`, its number; if it does not, the second step, with
/// no `error`; if it is Hidden, the block with `error=solucion-no-disponible`, its poster told
/// the same. Of two posts of one Repository at once, one is stored and the other answered so.
///
/// What was typed breaks a rule: `Location` is the second step,
/// `/problemas/<number>-<slug>/proponer?repositorio=<address>&error=<code>`, with the fields sent, by
/// their names here; when the address would pass 28 KiB, the longest texts are left out, no more of
/// them than needed, and it ends with `incompleto=1`. The codes are `nombre` (blank) and `nombre-largo`; `descripcion` (blank)
/// and `descripcion-larga`; and for Where to use it `uso-espacios`, `uso-https` (another
/// scheme), `uso-credenciales` (a user name or a password), `uso-ip`, `uso-dominio` and
/// `uso-largo`. Then, as on a Problem's form, the Categories ticked, `categoria` (none, a slug the
/// list does not hold counting as not ticked), `categorias-demasiadas` (more than three) and
/// `categoria-otro` ("Otro" with another); and the Tags, split on commas, each one a maintainer
/// merged into another read as that one: `etiqueta-forma&etiqueta=<tag>` (out of shape),
/// `etiqueta-no-disponible&etiqueta=<tag>` (refused) and `etiquetas-demasiadas` (more than six).
/// They are the Solution's own, whatever the Problem's.
///
/// Then the caps, counted from every Solution stored in a rolling window, a Hidden one and the
/// record of a Removed one included, and never from the Problems: the whole site has taken 60
/// Solutions in the last hour or 200 in the last day, `limite-sitio`; the Member posted one in the
/// last minute, `limite-minuto`; within 24 hours of consenting, they posted 2 in the last day,
/// `limite-primer-dia`; after that, 5 in the last day, `limite-diario`. `Location` is the block with
/// that `error` and the wait until one more fits, rounded up, as `minutos=<n>` under an hour and
/// `horas=<n>` otherwise. The Solution that fills a cap of the whole site emails the Operator. Last,
/// the Tags it would create take the Member past 20 new Tags in the last 24 hours, on Problems and
/// Solutions together: the second step with `error=limite-etiquetas&horas=<n>`.
///
/// A Solution posted is answered with the Problem's page,
/// `/problemas/<number>-<slug>?aviso=solucion-publicada`. So is the same Member posting the same
/// Repository for the same Problem again within 10 minutes, which stores nothing more.
#[utoipa::path(
    post,
    path = "/{number}/solutions",
    tag = "solutions",
    operation_id = "postSolution",
    security((), ("sessionCookie" = [])),
    params(("number" = i64, Path, description = "The Problem's public number, from 1")),
    request_body(content = SolutionForm, content_type = "application/x-www-form-urlencoded"),
    responses(
        (
            status = SEE_OTHER,
            description = "The Solution was posted, or the same one was moments before, and \
                           `Location` is the Problem's page with `aviso=solucion-publicada`; or \
                           it was refused and `Location` is the login page, the page that asks \
                           to accept the Privacy notice, the block on the Problem's page with an \
                           `error`, the second step, or `/problemas/<number>`.",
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
async fn post_solution(
    State(state): State<AppState>,
    member: Option<CurrentMember>,
    number: Result<Path<String>, PathRejection>,
    // Every field as a pair, since `category` comes once per box ticked.
    form: Result<Form<Vec<(String, String)>>, FormRejection>,
) -> Result<Response, AppError> {
    let number = number_in_path(number).ok_or(AppError::NoProblem)?;
    // Nobody logged in answers before the body is judged.
    let Some(CurrentMember(member)) = member else {
        return Ok(proposing_outcome::log_in_first(number));
    };
    let Form(fields) = form?;
    let form = TypedSolution::from_fields(fields);
    let categories = form.categories();
    let request = PostSolutionRequest {
        member: &member,
        consent_version: CONSENT_VERSION,
        id: Uuid::now_v7(),
        number: Some(number),
        repository: &form.repository,
        name: &form.name,
        description: &form.description,
        where_to_use: Some(&form.where_to_use),
        categories: &categories,
        tags: &form.tags,
    };
    match posted_and_logged(&state, request).await {
        Ok(SolutionPosted::Stored { problem, .. } | SolutionPosted::Repeat { problem, .. }) => {
            Ok(proposing_outcome::posted(&problem))
        }
        Err(PostSolutionError::ConsentNotCurrent) => Ok(site_pages::accept_privacy_notice_first()),
        Err(PostSolutionError::Blocked) => blocked(&state, number).await,
        // The path always names one, so the first never comes.
        Err(PostSolutionError::NoProblemChosen { .. } | PostSolutionError::NoProblem { .. }) => {
            Ok(proposing_outcome::no_problem(number))
        }
        Err(PostSolutionError::Refused { problem, refusal }) => {
            Ok(proposing_outcome::not_posted(&problem, &refusal, &form))
        }
        Err(PostSolutionError::NoMember) => Ok(proposing_outcome::log_in_first(number)),
        Err(PostSolutionError::Repository(error)) => Err(error.into()),
    }
}

/// Posts what `request` holds and logs what became of it, where it helps, whichever way in it
/// came by. No line holds the **Repository's** path, the name, the description or a **Tag**.
pub(super) async fn posted_and_logged(
    state: &AppState,
    request: PostSolutionRequest<'_>,
) -> Result<SolutionPosted, PostSolutionError> {
    let members = PgMemberRepository::new(&state.pool, &state.block_list_key);
    let checks = PgRepositoryCheckRepository::new(&state.pool);
    let solutions = PgSolutionRepository::new(&state.pool);
    let tag_pool = PgTagRepository::new(&state.pool);
    let now = OffsetDateTime::now_utc();
    let operator = &state.email_sender;
    let member_id = request.member.id();
    let posted = application::post_solution(
        &members, &checks, &solutions, &tag_pool, operator, request, now,
    )
    .await;
    match &posted {
        Ok(SolutionPosted::Stored {
            problem,
            solution,
            fills_site_cap,
        }) => log_solution_posted(member_id, solution.number, problem.number, *fills_site_cap),
        Err(PostSolutionError::Blocked) => log_blocked_post(member_id),
        Err(PostSolutionError::Refused { refusal, .. }) => log_post_refusal(member_id, refusal),
        _ => {}
    }
    posted
}

/// Posts what `request` holds, a **Solution** and the new **Problem** it addresses, and logs what
/// became of it, where it helps, with the lines a post of each has alone. No line holds what a
/// post of either leaves out, the **Problem's** title, description and **Place** included.
pub(super) async fn posted_with_new_problem_and_logged(
    state: &AppState,
    request: PostWithNewProblemRequest<'_>,
) -> Result<PostedWithNewProblem, PostWithNewProblemError> {
    let members = PgMemberRepository::new(&state.pool, &state.block_list_key);
    let checks = PgRepositoryCheckRepository::new(&state.pool);
    let solutions = PgSolutionRepository::new(&state.pool);
    let tag_pool = PgTagRepository::new(&state.pool);
    let now = OffsetDateTime::now_utc();
    let operator = &state.email_sender;
    let member_id = request.solution.member.id();
    let posted = application::post_solution_with_new_problem(
        &members, &checks, &solutions, &tag_pool, operator, request, now,
    )
    .await;
    match &posted {
        Ok(PostedWithNewProblem::Stored {
            solution,
            fills_solution_cap,
            problem,
            fills_problem_cap,
        }) => {
            problems::log_problem_posted(member_id, problem.number, *fills_problem_cap);
            log_solution_posted(
                member_id,
                solution.number,
                problem.number,
                *fills_solution_cap,
            );
        }
        Err(PostWithNewProblemError::Blocked) => log_blocked_post(member_id),
        Err(PostWithNewProblemError::Solution(refusal)) => log_post_refusal(member_id, refusal),
        Err(PostWithNewProblemError::Problem {
            refusal: NewProblemRefusal::CapReached(reached),
            ..
        }) => problems::log_posting_cap(member_id, *reached),
        _ => {}
    }
    posted
}

/// Logs that a **Member** posted the **Solution** numbered `number` for the **Problem** numbered
/// `problem_number`, warning when it filled `cap` of the whole site.
fn log_solution_posted(
    member_id: MemberId,
    number: i64,
    problem_number: i64,
    cap: Option<PostingCap>,
) {
    tracing::info!(%member_id, number, problem_number, "a Member posted a Solution");
    if let Some(cap) = cap {
        log_site_cap_filled(member_id, number, cap);
    }
}

/// Logs that a **Blocked** **Member** tried to post a **Solution**.
fn log_blocked_post(member_id: MemberId) {
    tracing::info!(%member_id, "a Blocked Member's Solution was refused");
}

/// Logs that a cap refused a **Solution**, of posts or of new **Tags**; any other `refusal` is the
/// **Member's** to put right and is not logged.
fn log_post_refusal(member_id: MemberId, refusal: &SolutionRefusal) {
    match refusal {
        SolutionRefusal::CapReached(reached) => log_posting_cap(member_id, *reached),
        SolutionRefusal::TagCapReached { .. } => {
            tracing::info!(%member_id, "a Solution was refused by the cap on new Tags");
        }
        _ => {}
    }
}

/// Logs that the **Solution** numbered `number` filled a cap of the whole site, as for a
/// **Problem**.
fn log_site_cap_filled(member_id: MemberId, number: i64, cap: PostingCap) {
    tracing::warn!(
        %member_id,
        number,
        limit = cap.limit(),
        window_hours = cap.window().whole_hours(),
        "a Solution filled the site-wide posting cap; posting Solutions is closed until the window rolls over"
    );
}

/// A logged-in Member says that a Solution already on the site addresses a Problem too, the second
/// step of proposing a Repository that is one. Any Member may, whoever posted either.
///
/// The button "Enlazar con este Problema" is a plain HTML form with no fields that posts here, so
/// every answer but a cross-site request, or a number that is not one, is a `303`. The checks run
/// in this order, and the first that fails answers; nothing is stored on a refusal. The first
/// three are those of checking a Repository: nobody is logged in, the Member's consent is to an
/// older Privacy notice, the Member is Blocked. No Problem anyone can see has the number:
/// `Location` is `/problemas/<number>`, which renders the `404` page. The rest return to the
/// block, `/problemas/<number>-<slug>?error=<code>#proponer`. No Solution anyone can see has the
/// number, as when it is Hidden, its poster told the same: `solucion-no-disponible`. It already
/// addresses the Problem: `ya-atiende&solucion=<n>`. Last, the Member's cap: they said it of one in
/// the last minute, `limite-enlazar-minuto`; within 24 hours of consenting, of 5 in the last day,
/// `limite-enlazar-primer-dia`; after that, of 10 in the last day, `limite-enlazar-diario`; each with
/// the wait until one more fits, as `minutos=<n>` or `horas=<n>`. One undone since still counts;
/// posting a Solution never does.
///
/// Who said it and when are stored, and who is never sent by any read. `Location` is the
/// Problem's page, `/problemas/<number>-<slug>?aviso=solucion-enlazada`, and so it is when the same
/// Member says the same again within 10 minutes, which stores nothing more.
#[utoipa::path(
    post,
    path = "/{number}/solutions/{solution}/address",
    tag = "solutions",
    operation_id = "sayItAddresses",
    security((), ("sessionCookie" = [])),
    params(
        ("number" = i64, Path, description = "The Problem's public number, from 1"),
        ("solution" = i64, Path, description = "The Solution's public number, from 1"),
    ),
    responses(
        (
            status = SEE_OTHER,
            description = "The Solution addresses the Problem, or the Member said so moments before, and \
                           `Location` is the Problem's page with `aviso=solucion-enlazada`; or it \
                           was refused and `Location` is the login page, the page that asks to \
                           accept the Privacy notice, the block on the Problem's page with an \
                           `error`, or `/problemas/<number>`.",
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
            description = "The number is not one a Problem or a Solution could have",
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
async fn say_it_addresses(
    State(state): State<AppState>,
    member: Option<CurrentMember>,
    numbers: Result<Path<(String, String)>, PathRejection>,
) -> Result<Response, AppError> {
    let (number, solution) = problem_and_solution_numbers(numbers)?;
    let Some(CurrentMember(member)) = member else {
        return Ok(proposing_outcome::log_in_first(number));
    };
    let request = SayItAddressesRequest {
        member: &member,
        consent_version: CONSENT_VERSION,
        number,
        solution,
    };
    match said_and_logged(&state, request).await {
        Ok(problem) => Ok(proposing_outcome::said(&problem)),
        Err(SayItAddressesError::ConsentNotCurrent) => {
            Ok(site_pages::accept_privacy_notice_first())
        }
        Err(SayItAddressesError::Blocked) => blocked(&state, number).await,
        Err(SayItAddressesError::NoProblem) => Ok(proposing_outcome::no_problem(number)),
        Err(SayItAddressesError::Refused { problem, refusal }) => {
            Ok(proposing_outcome::not_said(&problem, refusal))
        }
        Err(SayItAddressesError::NoMember) => Ok(proposing_outcome::log_in_first(number)),
        Err(SayItAddressesError::Repository(error)) => Err(error.into()),
    }
}

/// Runs the use case that says a **Solution** addresses a **Problem**, from either one's page,
/// answers the Problem it was said of, now or moments before, and logs what became of it where it
/// helps.
async fn said_and_logged(
    state: &AppState,
    request: SayItAddressesRequest<'_>,
) -> Result<ProposalProblem, SayItAddressesError> {
    let members = PgMemberRepository::new(&state.pool, &state.block_list_key);
    let checks = PgRepositoryCheckRepository::new(&state.pool);
    let solutions = PgSolutionRepository::new(&state.pool);
    let now = OffsetDateTime::now_utc();
    let member_id = request.member.id();
    let said = application::say_it_addresses(&members, &checks, &solutions, request, now).await;
    match &said {
        Ok(StatementMade::Stored(_)) => {
            // Without the Member, as for a Vote: who said it is shown to nobody.
            tracing::info!(
                number = request.solution,
                problem_number = request.number,
                "a Member said that a Solution addresses a Problem"
            );
        }
        Err(SayItAddressesError::Blocked) => {
            tracing::info!(%member_id, "a Blocked Member's statement was refused");
        }
        Err(SayItAddressesError::Refused {
            refusal: StatementRefusal::CapReached(reached),
            ..
        }) => log_statement_cap(member_id, *reached),
        _ => {}
    }
    said.map(|(StatementMade::Stored(problem) | StatementMade::Repeat(problem))| problem)
}

/// A logged-in Member says on a Solution's page that it addresses another Problem, the one the
/// form names. Any Member may, whoever posted either.
///
/// The block with the id `otro-problema` is a plain HTML form that posts here, so every answer but
/// a malformed or cross-site request, or a number that is not one, is a `303`. It is the statement
/// made from the Problem's page, under the same rules, in the same order, with the same caps, which
/// count both together; nothing is stored on a refusal. Nobody is logged in: `Location` is
/// `/entrar?destino=otro-problema-<number>`, and logging in lands on the block. The Member's
/// consent is to an older Privacy notice: it is `/privacidad/aceptar`. No Solution anyone can see
/// has the number, as when it is Hidden: `/soluciones/<number>`, which renders the `404` page, or
/// the Hidden Solution to its poster.
///
/// Every other refusal returns to the block,
/// `/soluciones/<number>-<slug>?error=<code>#otro-problema`. `problem` names no Problem, which is
/// answered before the rules are asked: `problema`. The Member is Blocked: `bloqueado`. No Problem
/// anyone can see has the number, as when it is Hidden or Removed: `problema-no-disponible`. The
/// Solution already addresses it: `ya-atiende&problema=<n>`, its number. The Member's cap is
/// reached: `limite-enlazar-minuto`, `limite-enlazar-primer-dia` or `limite-enlazar-diario`, each
/// with the wait until one more fits, as `minutos=<n>` or `horas=<n>`.
///
/// Once said, `Location` is the Solution's page,
/// `/soluciones/<number>-<slug>?aviso=solucion-enlazada`, and so it is when the same Member says
/// the same again within 10 minutes, which stores nothing more. It is undone on the Problem's page.
#[utoipa::path(
    post,
    path = "/{number}/address",
    tag = "solutions",
    operation_id = "sayItAddressesAnother",
    security((), ("sessionCookie" = [])),
    params(("number" = i64, Path, description = "The Solution's public number, from 1")),
    request_body(
        content = AddressForm,
        content_type = "application/x-www-form-urlencoded",
    ),
    responses(
        (
            status = SEE_OTHER,
            description = "The Solution addresses the Problem, or the Member said so moments before, and \
                           `Location` is the Solution's page with `aviso=solucion-enlazada`; or it \
                           was refused and `Location` is the login page, the page that asks to \
                           accept the Privacy notice, the block on the Solution's page with an \
                           `error`, or `/soluciones/<number>`.",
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
async fn say_it_addresses_another(
    State(state): State<AppState>,
    member: Option<CurrentMember>,
    number: Result<Path<String>, PathRejection>,
    form: Result<Form<AddressForm>, FormRejection>,
) -> Result<Response, AppError> {
    let number = number_in_path(number).ok_or(AppError::NoSolution)?;
    // Nobody logged in answers before the body is judged.
    let Some(CurrentMember(member)) = member else {
        return Ok(addressing_outcome::log_in_first(number));
    };
    let Form(form) = form?;
    let Some(problem) = post_number(form.problem.trim()) else {
        return at_visible_name(&state, number, addressing_outcome::no_problem_chosen).await;
    };
    let request = SayItAddressesRequest {
        member: &member,
        consent_version: CONSENT_VERSION,
        number: problem,
        solution: number,
    };
    match said_and_logged(&state, request).await {
        Ok(_) => at_visible_name(&state, number, addressing_outcome::said).await,
        Err(SayItAddressesError::ConsentNotCurrent) => {
            Ok(site_pages::accept_privacy_notice_first())
        }
        Err(SayItAddressesError::Blocked) => {
            at_visible_name(&state, number, addressing_outcome::blocked).await
        }
        Err(SayItAddressesError::NoProblem) => {
            at_visible_name(&state, number, addressing_outcome::problem_unavailable).await
        }
        Err(SayItAddressesError::Refused { refusal, .. }) => {
            at_visible_name(&state, number, |number, name| {
                addressing_outcome::not_said(number, name, problem, refusal)
            })
            .await
        }
        Err(SayItAddressesError::NoMember) => Ok(addressing_outcome::log_in_first(number)),
        Err(SayItAddressesError::Repository(error)) => Err(error.into()),
    }
}

/// The page `page` builds for the **Solution** numbered `number` by its name, which the use case
/// that says what it addresses does not answer; read as anyone sees it. With none, it is the bare
/// number, which renders the `404` page, or a **Hidden** Solution to its poster.
async fn at_visible_name(
    state: &AppState,
    number: i64,
    page: impl FnOnce(i64, &str) -> Response,
) -> Result<Response, AppError> {
    let solution = infrastructure::by_number(&state.pool, number, None).await?;
    Ok(solution.map_or_else(
        || addressing_outcome::no_solution(number),
        |solution| page(number, &solution.name),
    ))
}

/// A logged-in Member casts a Vote on a Solution, that it deserves to be used, then the browser is
/// sent back where the pill was pressed.
///
/// It answers as casting one on a Problem does, by the same rules and checks, in the same order.
/// The Vote is on the Solution, whichever Problem's page it was listed on, and changes no count of
/// a Problem's. Every answer but a malformed or cross-site request, or a number that is not one,
/// is a `303`. The form's `desde` names where the pill was: `lista`, the list newest first, is
/// answered `/soluciones#solucion-<number>`; `mas-votados`, the list by Votes,
/// `/soluciones?orden=votos#solucion-<number>`, each with the `categoria`, the `etiqueta` and the
/// `pagina` the form sends beside it, so a narrowed list or a later page is returned to as it was;
/// `inicio`, the home page, `/#solucion-<number>`; anything else, or nothing, the Solution's page, `/soluciones/<number>-<slug>`. A Member who already holds a Vote on the Solution is answered the
/// same, and keeps the one they hold. A Vote has no cap, a Member may vote for a Solution they
/// posted, and the Solution's last change does not move. The first check that fails answers, and
/// nothing changes on any refusal. Nobody is logged in: `Location` is
/// `/entrar?destino=solucion-<number>`, and logging in lands on the Solution's page. The Member's
/// consent is to an older Privacy notice: it is `/privacidad/aceptar`. The Member is Blocked: back
/// where the pill was pressed, with an `error` of `VoteCode` before the fragment, which
/// `HomePageError` and `PostListPageError` nest. No Solution anyone can see
/// has the number, as when it is Hidden, even to the Member who posted it: it is
/// `/soluciones/<number>`, which renders the `404` page, or the Hidden Solution to its poster.
#[utoipa::path(
    post,
    path = "/{number}/vote",
    tag = "solutions",
    operation_id = "castVoteOnSolution",
    security((), ("sessionCookie" = [])),
    params(("number" = i64, Path, description = "The Solution's public number, from 1")),
    request_body(content = VoteForm, content_type = "application/x-www-form-urlencoded"),
    responses(
        (
            status = SEE_OTHER,
            description = "The Vote was cast, or already was, and `Location` is where the pill \
                           was pressed; or it was refused and `Location` is the login page, the \
                           page that asks to accept the Privacy notice, where the pill was \
                           pressed with an `error`, or `/soluciones/<number>`.",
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
async fn cast_vote(
    State(state): State<AppState>,
    member: Option<CurrentMember>,
    number: Result<Path<String>, PathRejection>,
    form: Result<Form<VoteForm>, FormRejection>,
) -> Result<Response, AppError> {
    vote(&state, VoteAction::Cast, member, number, form).await
}

/// A logged-in Member withdraws their Vote on a Solution, then the browser is sent back where the
/// pill was pressed.
///
/// It answers as casting a Vote on a Solution does, from the same checks in the same order, with
/// the same `desde` and the same addresses. A Member who holds no Vote on the Solution is answered
/// the same as one who did, and only the Member's own Vote is ever withdrawn. A Blocked Member's
/// Vote stays. A Vote on a Hidden Solution stays, and counts again once it is shown.
#[utoipa::path(
    post,
    path = "/{number}/vote/withdraw",
    tag = "solutions",
    operation_id = "withdrawVoteOnSolution",
    security((), ("sessionCookie" = [])),
    params(("number" = i64, Path, description = "The Solution's public number, from 1")),
    request_body(content = VoteForm, content_type = "application/x-www-form-urlencoded"),
    responses(
        (
            status = SEE_OTHER,
            description = "The Vote was withdrawn, or there was none, and `Location` is where \
                           the pill was pressed; or it was refused and `Location` is the login \
                           page, the page that asks to accept the Privacy notice, where the \
                           pill was pressed with an `error`, or `/soluciones/<number>`.",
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
async fn withdraw_vote(
    State(state): State<AppState>,
    member: Option<CurrentMember>,
    number: Result<Path<String>, PathRejection>,
    form: Result<Form<VoteForm>, FormRejection>,
) -> Result<Response, AppError> {
    vote(&state, VoteAction::Withdraw, member, number, form).await
}

/// Hands a **Vote** to its use case and answers where the browser goes next.
async fn vote(
    state: &AppState,
    action: VoteAction,
    member: Option<CurrentMember>,
    number: Result<Path<String>, PathRejection>,
    form: Result<Form<VoteForm>, FormRejection>,
) -> Result<Response, AppError> {
    let number = number_in_path(number).ok_or(AppError::NoSolution)?;
    let post = PostNumber::solution(number);
    // Nobody logged in answers before the body is read.
    let Some(CurrentMember(member)) = member else {
        return Ok(site_pages::log_in_to_return_to(post));
    };
    let Form(form) = form?;
    let pressed = PillPressed::new(member, post, &form);
    let request = pressed.request();
    let members = PgMemberRepository::new(&state.pool, &state.block_list_key);
    let votes = PgSolutionVoteRepository::new(&state.pool);
    let now = OffsetDateTime::now_utc();
    let voted = match action {
        VoteAction::Cast => application::cast_vote(&members, &votes, request, now).await,
        VoteAction::Withdraw => application::withdraw_vote(&members, &votes, request, now).await,
    };
    let visible_name = async {
        let solution = infrastructure::by_number(&state.pool, number, None).await?;
        Ok(solution.map(|solution| solution.name))
    };
    pressed
        .answer(voted.map(|solution| solution.name), visible_name)
        .await
}

/// Logs that the cap on statements refused one, at either step.
fn log_statement_cap(member_id: MemberId, reached: CapReached) {
    tracing::info!(
        %member_id,
        ?reached,
        "a statement that a Solution addresses a Problem was refused by its cap"
    );
}

/// The numbers of the **Problem** and of the **Solution** a path names, if they are ones.
fn problem_and_solution_numbers(
    numbers: Result<Path<(String, String)>, PathRejection>,
) -> Result<(i64, i64), AppError> {
    let Path((number, solution)) = numbers.map_err(|_| AppError::NoProblem)?;
    let number = post_number(&number).ok_or(AppError::NoProblem)?;
    let solution = post_number(&solution).ok_or(AppError::NoSolution)?;
    Ok((number, solution))
}

/// The logged-in Member who said that a Solution addresses a Problem undoes it.
///
/// The button "Quitar de este Problema" is a plain HTML form with no fields that posts here, so
/// every answer but a cross-site request, or a number that is not one, is a `303`. A Blocked
/// Member, and one whose consent is to an older Privacy notice, may undo it too, since it only
/// takes something off the site. Nobody is logged in: `Location` is
/// `/entrar?destino=solucion-para-<number>`. No Problem anyone can see has the number, as when it is
/// Hidden, even to the Member who posted it: it is `/problemas/<number>`, which renders the `404`
/// page. The rest lead to the Problem's page, `/problemas/<number>-<slug>?error=<code>`. No
/// Solution anyone can see has the number, as when it was Hidden or Removed since:
/// `desenlazar-no-disponible`. Another Member said it, or one who left the site:
/// `desenlazar-ajena`. It is the last Problem the Solution is said to address, Hidden ones counted:
/// `desenlazar-ultima`.
///
/// Undone, `Location` is `/problemas/<number>-<slug>?aviso=solucion-desenlazada`, and so it is when
/// nobody says any more that the Solution addresses the Problem. The statement still counts toward
/// the cap on saying it.
#[utoipa::path(
    post,
    path = "/{number}/solutions/{solution}/withdraw",
    tag = "solutions",
    operation_id = "withdrawStatement",
    security((), ("sessionCookie" = [])),
    params(
        ("number" = i64, Path, description = "The Problem's public number, from 1"),
        ("solution" = i64, Path, description = "The Solution's public number, from 1"),
    ),
    responses(
        (
            status = SEE_OTHER,
            description = "The Solution is not said to address the Problem any more, and \
                           `Location` is the Problem's page with `aviso=solucion-desenlazada`; or \
                           it was refused and `Location` is the login page, the Problem's page \
                           with an `error`, or `/problemas/<number>`.",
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
            description = "The number is not one a Problem or a Solution could have",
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
async fn withdraw_statement(
    State(state): State<AppState>,
    member: Option<CurrentMember>,
    numbers: Result<Path<(String, String)>, PathRejection>,
) -> Result<Response, AppError> {
    let (number, solution) = problem_and_solution_numbers(numbers)?;
    let Some(CurrentMember(member)) = member else {
        return Ok(proposing_outcome::log_in_first(number));
    };
    let request = WithdrawStatementRequest {
        member_id: member.id(),
        number,
        solution,
    };
    let checks = PgRepositoryCheckRepository::new(&state.pool);
    let solutions = PgSolutionRepository::new(&state.pool);
    match application::withdraw_statement(&checks, &solutions, request).await {
        Ok(problem) => {
            tracing::info!(
                number = solution,
                problem_number = number,
                "a Solution is no longer said to address a Problem"
            );
            Ok(proposing_outcome::withdrawn(&problem))
        }
        Err(WithdrawStatementError::NoProblem) => Ok(proposing_outcome::no_problem(number)),
        Err(WithdrawStatementError::NoSolution { problem }) => {
            Ok(proposing_outcome::nothing_to_withdraw(&problem))
        }
        Err(WithdrawStatementError::Refused { problem, refusal }) => {
            Ok(proposing_outcome::not_withdrawn(&problem, refusal))
        }
        Err(WithdrawStatementError::NoMember) => Ok(proposing_outcome::log_in_first(number)),
        Err(WithdrawStatementError::Repository(error)) => Err(error.into()),
    }
}

/// The Solutions that address a Problem, all of them, most **Votes** first and, among equal
/// counts, the one it was said of first leading, each with whether the Member asking may undo that
/// it does; and whether they may propose another.
///
/// `mayWithdraw` is true only for the Member who said it, and never for the last Problem a Solution
/// is said to address, Hidden ones counted. On a Hidden Problem it is always false.
///
/// A Hidden Solution is left out, for the Member who posted it too. A Hidden Problem is a `404`
/// to anyone but the logged-in Member it was posted by, as the read of the Problem is.
///
/// `proposing` is what the block "Proponer una Solución" shows them, from the checks the first step
/// makes before it has an address: a Blocked Member is refused first, then one who checked 20
/// Repositories in the last 24 hours, with the wait until one more fits. Last, one who can neither
/// post a Solution nor say that one addresses a Problem, with the limit of the two that opens first
/// and its wait; either alone leaves it open, since the site cannot know which the Repository needs
/// before it has the address. It is null when nobody is logged
/// in, and on a Hidden Problem, which nobody may propose a Solution for.
#[utoipa::path(
    get,
    path = "/{number}/solutions",
    tag = "solutions",
    operation_id = "listProblemSolutions",
    security((), ("sessionCookie" = [])),
    params(("number" = i64, Path, description = "The Problem's public number, from 1")),
    responses(
        (status = OK, description = "The Problem's Solutions", body = ProblemSolutionsResponse),
        (
            status = NOT_FOUND,
            description = "No Problem the person asking may see has this number, or it is not a \
                           number at all",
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
async fn of_problem(
    State(state): State<AppState>,
    member: Option<CurrentMember>,
    number: Result<Path<String>, PathRejection>,
) -> Result<Json<ProblemSolutionsResponse>, AppError> {
    let number = number_in_path(number).ok_or(AppError::NoProblem)?;
    let member = member.map(|CurrentMember(member)| member);
    let reader = member.as_ref().map(Member::id);
    let problem = problems::by_number(&state.pool, number, reader)
        .await?
        .ok_or(AppError::NoProblem)?;
    // Nothing is withdrawn on a Hidden Problem, so nobody is told they may.
    let withdrawer = reader.filter(|_| !problem.hidden);
    let listed = infrastructure::of_problem(&state.pool, problem.id, withdrawer).await?;
    let cards = infrastructure::on_cards(&state.pool, &listed, reader).await?;
    let proposing = match member {
        Some(member) if !problem.hidden => {
            let members = PgMemberRepository::new(&state.pool, &state.block_list_key);
            let checks = PgRepositoryCheckRepository::new(&state.pool);
            let now = OffsetDateTime::now_utc();
            let solutions = PgSolutionRepository::new(&state.pool);
            let proposing =
                application::proposing_state(&members, &checks, &solutions, &member, now).await?;
            Some(proposing)
        }
        _ => None,
    };
    Ok(Json(ProblemSolutionsResponse::new(
        listed, cards, proposing,
    )))
}

/// The second list of a Member's Public page, by their Username in any capitals and accents
/// (ADR 0013): the Username as typed and folded, the key of their Avatar if they have one, whether
/// the logged-in Member asking is that Member, one page of the Solutions they posted, newest
/// first, each with its excerpt and whether it is Hidden, and how many Problems they posted, which
/// the page's other read lists.
///
/// A Solution they only said addresses a Problem is not among them. Their Hidden posts are listed
/// and counted only to the Member themselves. A Member who posted none has an empty page. Nothing
/// else about the Member is sent. Paging is the list of Problems', by offset.
#[utoipa::path(
    get,
    path = "/members/{username}/solutions",
    tag = "solutions",
    operation_id = "readPublicPageSolutions",
    security((), ("sessionCookie" = [])),
    params(
        ("username" = String, Path, description = "The Member's Username, in any capitals and accents"),
        PageParams,
    ),
    responses(
        (
            status = OK,
            description = "The Solutions the Member posted",
            body = PublicPageSolutionsResponse,
        ),
        (
            status = BAD_REQUEST,
            description = "Invalid query parameters",
            body = ProblemDetails,
            content_type = "application/problem+json",
        ),
        (
            status = NOT_FOUND,
            description = "No Member has this Username, as once they left the site, or it could \
                           not be one",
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
async fn public_page_solutions(
    State(state): State<AppState>,
    member: Option<CurrentMember>,
    typed: Result<Path<String>, PathRejection>,
    params: Result<Query<PageParams>, QueryRejection>,
) -> Result<Json<PublicPageSolutionsResponse>, AppError> {
    let Path(typed) = typed.map_err(|_| AppError::NoMember)?;
    let Query(params) = params?;
    let page = PageRequest::try_from(params)?;
    let owner = public_page_member(&state.pool, typed).await?;
    let reader = member.map(|CurrentMember(member)| member.id());
    let listed = infrastructure::posted_by_member(
        &state.pool,
        owner.id,
        page.limit(),
        page.offset(),
        reader,
    )
    .await?;
    let count = infrastructure::count_posted_by_member(&state.pool, owner.id, reader).await?;
    let problems = problems::count_posted_by_member(&state.pool, owner.id, reader).await?;
    let cards = infrastructure::on_cards(&state.pool, &listed, reader).await?;
    let items = PublicPageSolutionResponse::each(listed, cards);
    let is_me = reader == Some(owner.id);
    Ok(Json(PublicPageSolutionsResponse::new(
        &owner.username,
        owner.avatar.as_ref(),
        is_me,
        // Guarded twice, as the list of their Problems guards it.
        is_me && count.any_hidden,
        problems.total,
        Page::new(page, items, count.total),
    )))
}

/// One page of the list of every Solution anyone can see, newest first or by **Votes**, each
/// as a **Public page** shows it, whether or not it still addresses a Problem: with how many
/// Problems anyone can see it addresses, the one of them it was said to address first, its own
/// **Categories** and **Tags**, its count of **Votes** and whether the logged-in Member asking
/// holds one.
///
/// The list may be narrowed by one **Category**, by one **Tag** typed in any capitals and
/// accents, or by both, and the answer names them: the Category by its slug and name, the Tag
/// by its display form. Both are the Solutions' own, whatever the Problems they address are filed
/// under or carry, so a Solution whose Problems are all Hidden or Removed keeps its place in every
/// list. A Solution filed under no Category is in no list narrowed by one. A Category the list of
/// them does not hold is a `404`; one that holds no Solutions is an empty page. A Tag no Solution
/// anyone can see carries is a `404`, whether nobody ever used it or only Problems or Hidden
/// Solutions carry it, to their poster too.
///
/// A **Hidden** Solution is listed for nobody, its poster included, and a Hidden Problem counts
/// for nobody, so the answer is the same for everyone but `votedByMe`. Paging is the list of
/// Problems', by offset in either order, so a Solution may move between pages while someone pages.
#[utoipa::path(
    get,
    path = "",
    tag = "solutions",
    operation_id = "listSolutions",
    security((), ("sessionCookie" = [])),
    params(PageParams, ListOrderParams, SolutionListParams),
    responses(
        (status = OK, description = "A page of Solutions, and what narrowed it", body = SolutionListResponse),
        (
            status = BAD_REQUEST,
            description = "Invalid query parameters",
            body = ProblemDetails,
            content_type = "application/problem+json",
        ),
        (
            status = NOT_FOUND,
            description = "No Category has the slug asked for, or no Solution anyone can see \
                           carries the Tag asked for",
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
async fn list(
    State(state): State<AppState>,
    member: Option<CurrentMember>,
    params: Result<Query<PageParams>, QueryRejection>,
    order: Result<Query<ListOrderParams>, QueryRejection>,
    narrowing: Result<Query<SolutionListParams>, QueryRejection>,
) -> Result<Json<SolutionListResponse>, AppError> {
    let Query(params) = params?;
    let Query(order) = order?;
    let Query(narrowing) = narrowing?;
    let page = PageRequest::try_from(params)?;
    let narrowed = Narrowed::look_up(
        &state.pool,
        PostKind::Solution,
        narrowing.category,
        narrowing.tag,
    )
    .await?;
    let solutions = infrastructure::list(
        &state.pool,
        ListOrder::from(order),
        narrowed.narrowing(),
        page.limit(),
        page.offset(),
    )
    .await?;
    let total = infrastructure::count(&state.pool, narrowed.narrowing()).await?;
    let reader = member.map(|CurrentMember(member)| member.id());
    let cards = infrastructure::on_cards(&state.pool, &solutions, reader).await?;
    let items = SolutionSummaryResponse::each(solutions, cards);
    Ok(Json(SolutionListResponse {
        page: Page::new(page, items, total),
        tag: narrowed.tag_display(),
        category: narrowed.category.map(CategoryResponse::from),
    }))
}

/// One page of the Solutions that hold every word searched, in their name, their
/// **Repository's** path, the names of their **Categories**, their **Tags** or their description,
/// best match first, each as a **Public page** shows it, with the words as they were searched.
///
/// A name match ranks above a match on the path, a **Category** or a **Tag**, which rank the same,
/// and those above a description match; equal matches go newest first. Capitals, accents and ñ do not matter, and a plural finds its
/// singular. The owner, the **Repository's** name alone, one word of that name and any stretch
/// of whole parts of the path each find the Solution. **Where to use it**, the **Member** it was
/// posted by and the **Problems** it addresses are not searched. A **Hidden** Solution is found
/// by nobody, its poster included: the answer is the same for everyone but `votedByMe`. Missing,
/// empty or only filler words, and words nothing holds nor resembles, answer no items and a `total` of 0,
/// never an error.
///
/// `total` counts the exact matches across every page. When nothing matches exactly, the answer
/// is instead at most 20 Solutions whose name, or the last part of whose path, is similar to the
/// words, most similar first, then newest, on page 1 whatever `page` and `perPage` say, with
/// `similar` true and `total` how many are listed.
///
/// The words are never stored nor logged; the log says only that a search for Solutions ran, how
/// many it matched exactly and whether it fell back to similar ones.
// The router matches this static path before `/{number}`, so "search" is never read as a
// number.
#[utoipa::path(
    get,
    path = "/search",
    tag = "solutions",
    operation_id = "searchSolutions",
    security((), ("sessionCookie" = [])),
    params(SearchParams, PageParams),
    responses(
        (status = OK, description = "A page of the Solutions found", body = SolutionSearchResultsResponse),
        (
            status = BAD_REQUEST,
            description = "Invalid query parameters",
            body = ProblemDetails,
            content_type = "application/problem+json",
        ),
        (
            status = INTERNAL_SERVER_ERROR,
            description = "The server could not complete the request, as when the search ran \
                           out of time",
            body = ProblemDetails,
            content_type = "application/problem+json",
        ),
    ),
)]
async fn search(
    State(state): State<AppState>,
    member: Option<CurrentMember>,
    words: Result<Query<SearchParams>, QueryRejection>,
    params: Result<Query<PageParams>, QueryRejection>,
) -> Result<Json<SolutionSearchResultsResponse>, AppError> {
    let Query(words) = words?;
    let Query(params) = params?;
    let page = PageRequest::try_from(params)?;
    let query = text::searched_words(&words.q);
    // An empty query matches nothing, so words that clean to nothing never reach the database.
    let found = if query.is_empty() {
        SolutionSearchReadModel::Matched {
            solutions: Vec::new(),
            total: 0,
        }
    } else {
        infrastructure::search(&state.pool, &query, page.limit(), page.offset()).await?
    };
    tracing::info!(
        matched = found.matched(),
        fell_back = found.fell_back(),
        "a search for Solutions ran"
    );
    let reader = member.map(|CurrentMember(member)| member.id());
    let cards = infrastructure::on_cards(&state.pool, found.solutions(), reader).await?;
    Ok(Json(SolutionSearchResultsResponse::new(
        found, page, query, cards,
    )))
}

/// One Solution in full, with its own **Categories**, in the list's order, and **Tags**, and with
/// the Problems it addresses that anyone can see, each with its count of Votes, in the order it was
/// said of each, and how many they are. Who said it is never sent. With them, its own count of
/// Votes and whether the logged-in Member asking holds one.
/// Its Images come in upload order, and, for the Member it was posted by, whether they may add
/// one more and if not why, as the read of a Problem says it: it is Hidden, it already holds
/// three, or an upload cap is reached, the whole site's or theirs, which counts the Images they
/// added to Problems and to Solutions together. `addressing` is what the block that says it
/// addresses another Problem shows any Member logged in, from the checks saying it makes: whether
/// they are Blocked, then the cap on such statements.
///
/// A Hidden Solution is read only by the logged-in Member it was posted by, marked `hidden`; to
/// anyone else it answers the same `404` as a number no Solution has. A Hidden Problem is left
/// out, for the Member who posted it too.
#[utoipa::path(
    get,
    path = "/{number}",
    tag = "solutions",
    operation_id = "readSolution",
    security((), ("sessionCookie" = [])),
    params(("number" = i64, Path, description = "The Solution's public number, from 1")),
    responses(
        (status = OK, description = "The Solution", body = SolutionResponse),
        (
            status = NOT_FOUND,
            description = "No Solution the person asking may see has this number, or it is not a \
                           number at all",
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
async fn read(
    State(state): State<AppState>,
    member: Option<CurrentMember>,
    number: Result<Path<String>, PathRejection>,
) -> Result<Json<SolutionResponse>, AppError> {
    let number = number_in_path(number).ok_or(AppError::NoSolution)?;
    let member = member.map(|CurrentMember(member)| member);
    let reader = member.as_ref().map(Member::id);
    let solution = infrastructure::by_number(&state.pool, number, reader)
        .await?
        .ok_or(AppError::NoSolution)?;
    let problems = problems::addressed_by(&state.pool, solution.id).await?;
    let filing = infrastructure::filing_of(&state.pool, &[solution.id])
        .await?
        .remove(&solution.id)
        .unwrap_or_default();
    let votes = infrastructure::votes_on(&state.pool, &[solution.id], reader)
        .await?
        .remove(&solution.id)
        .unwrap_or_default();
    let images = images_of(&state.pool, PostId::solution(solution.id)).await?;
    let addressing = match &member {
        Some(member) if !solution.hidden => {
            let members = PgMemberRepository::new(&state.pool, &state.block_list_key);
            let solutions = PgSolutionRepository::new(&state.pool);
            let now = OffsetDateTime::now_utc();
            Some(application::addressing_state(&members, &solutions, member, now).await?)
        }
        _ => None,
    };
    // Only the poster is told whether they may add one more, so only theirs reads the caps.
    let cap = match member.filter(|_| solution.posted_by_me) {
        Some(poster) => {
            image_upload_cap_reached(&state.pool, &poster, OffsetDateTime::now_utc()).await?
        }
        None => None,
    };
    Ok(Json(SolutionResponse::new(
        solution, filing, votes, problems, images, cap, addressing,
    )))
}

/// What the site's sitemap lists from the Solutions: the address and last change of every one
/// anyone can see, in order of number, whether or not it still addresses a Problem, and the slug
/// of each **Category** whose list of Solutions holds at least one, in the list of Categories'
/// order. A Hidden one is left out, for the Member who posted it too. Not paged: one sitemap
/// file holds 50,000 addresses.
// The router matches this static path before `/{number}`, so "sitemap" is never read as a
// number.
#[utoipa::path(
    get,
    path = "/sitemap",
    tag = "solutions",
    operation_id = "readSolutionSitemap",
    responses(
        (status = OK, description = "What the sitemap lists from the Solutions", body = SolutionSitemapResponse),
        (
            status = INTERNAL_SERVER_ERROR,
            description = "The server could not complete the request",
            body = ProblemDetails,
            content_type = "application/problem+json",
        ),
    ),
)]
async fn sitemap(State(state): State<AppState>) -> Result<Json<SolutionSitemapResponse>, AppError> {
    let solutions = infrastructure::sitemap(&state.pool).await?;
    let categories = infrastructure::categories_holding_a_solution(&state.pool).await?;
    Ok(Json(SolutionSitemapResponse {
        solutions: solutions
            .into_iter()
            .map(SolutionSitemapEntryResponse::from)
            .collect(),
        categories: categories
            .into_iter()
            .map(|category| category.slug)
            .collect(),
    }))
}

/// The Categories at least one Solution anyone can see is filed under, in the list of
/// Categories' order, which the row above the list of Solutions links to: every other one narrows
/// that list to nothing. A Hidden Solution counts for none, for the Member who posted it too.
// The router matches this static path before `/{number}`, as it does `/sitemap`.
#[utoipa::path(
    get,
    path = "/categories",
    tag = "solutions",
    operation_id = "listSolutionCategories",
    responses(
        (status = OK, description = "The Categories that hold a Solution, in the list's order", body = [CategoryResponse]),
        (
            status = INTERNAL_SERVER_ERROR,
            description = "The server could not complete the request",
            body = ProblemDetails,
            content_type = "application/problem+json",
        ),
    ),
)]
async fn categories(
    State(state): State<AppState>,
) -> Result<Json<Vec<CategoryResponse>>, AppError> {
    let categories = infrastructure::categories_holding_a_solution(&state.pool).await?;
    Ok(Json(
        categories.into_iter().map(CategoryResponse::from).collect(),
    ))
}

/// The logged-in Member who posted a Solution edits its name, its description, where to use it,
/// its Categories and its Tags.
///
/// The edit form is a plain HTML form that posts here, so every answer but a malformed or
/// cross-site request, or a number that is not one, is a `303`. What is sent overwrites what was
/// stored, and no earlier version is kept. The Repository is never edited: its host, its path and
/// its licence stay as they were when the Solution was posted, whatever the form holds.
///
/// The checks run in this order, and the first that fails answers; nothing is stored on a refusal.
/// Nobody is logged in: `Location` is `/entrar?destino=solucion-<number>`. The Member's consent is
/// to an older Privacy notice: it is `/privacidad/aceptar`. The Member is Blocked: it is the edit
/// page, `/soluciones/<number>-<slug>/editar?error=bloqueado`. No Solution this Member posted has
/// the number: it is `/soluciones/<number>`, which shows the Solution if they may see it and
/// renders the `404` page otherwise. The Solution is Hidden: it is its page, with
/// `error=edicion-oculto`. What was typed breaks a rule of posting: it is the edit page with the
/// code posting gives: `nombre`, `nombre-largo`, `descripcion`, `descripcion-larga`,
/// `uso-espacios`, `uso-https`, `uso-credenciales`, `uso-ip`, `uso-dominio` or `uso-largo`, or one
/// of the Categories or the Tags, as posting gives them; a Solution posted before Solutions had
/// Categories is filed under none, so its edit is refused with `categoria` until one is ticked. The
/// Tags the edit would create take the Member past 20 new Tags in a day, on Problems and Solutions
/// together: the edit page with `error=limite-etiquetas&horas=<n>`. A refusal of what was typed or
/// ticked carries the fields sent back to the edit page, as posting does.
///
/// A saved edit sets `editedAt`, one of the Categories or the Tags alone too, and one that changes
/// nothing, the Categories and the Tags compared as sets, sets no date; both are answered the
/// Solution's page, its slug from the name now stored, with `aviso=editado`. An edit counts toward
/// no posting cap.
#[utoipa::path(
    post,
    path = "/{number}/edit",
    tag = "solutions",
    operation_id = "editSolution",
    security((), ("sessionCookie" = [])),
    params(("number" = i64, Path, description = "The Solution's public number, from 1")),
    request_body(content = SolutionEditForm, content_type = "application/x-www-form-urlencoded"),
    responses(
        (
            status = SEE_OTHER,
            description = "The edit was saved, or changed nothing, and `Location` is the \
                           Solution's page with `aviso=editado`; or it was refused and \
                           `Location` is the login page, the page that asks to accept the \
                           Privacy notice, the edit page with an `error`, the Solution's page \
                           with an `error`, or `/soluciones/<number>`.",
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
async fn edit_solution(
    State(state): State<AppState>,
    member: Option<CurrentMember>,
    number: Result<Path<String>, PathRejection>,
    // Every field as a pair, since `category` comes once per box ticked.
    form: Result<Form<Vec<(String, String)>>, FormRejection>,
) -> Result<Response, AppError> {
    let number = number_in_path(number).ok_or(AppError::NoSolution)?;
    // Nobody logged in answers before the body is judged.
    let Some(CurrentMember(member)) = member else {
        return Ok(edit_outcome::log_in_first(number));
    };
    let Form(fields) = form?;
    let form = TypedSolution::from_fields(fields);
    let categories = form.categories();
    let request = EditSolutionRequest {
        member: &member,
        consent_version: CONSENT_VERSION,
        number,
        name: &form.name,
        description: &form.description,
        where_to_use: Some(&form.where_to_use),
        categories: &categories,
        tags: &form.tags,
    };
    let members = PgMemberRepository::new(&state.pool, &state.block_list_key);
    let solutions = PgSolutionRepository::new(&state.pool);
    let tag_pool = PgTagRepository::new(&state.pool);
    let now = OffsetDateTime::now_utc();
    let member_id = member.id();
    match application::edit_solution(&members, &solutions, &tag_pool, request, now).await {
        Ok(SolutionEdited::Saved(solution)) => {
            // The number alone, never a text, before or after: no earlier version is kept
            // anywhere, the logs included (ADR 0022).
            tracing::info!(%member_id, number, "a Member edited a Solution");
            Ok(edit_outcome::saved(&solution))
        }
        Ok(SolutionEdited::Unchanged(solution)) => Ok(edit_outcome::saved(&solution)),
        Err(refused) => answer_edit_refused(&state, number, member_id, refused, &form).await,
    }
}

/// Logs why an edit of the **Solution** numbered `number` was refused, where it helps, and sends
/// the browser back, with what was `typed` when that is what is wrong.
async fn answer_edit_refused(
    state: &AppState,
    number: i64,
    member_id: MemberId,
    refused: EditSolutionError,
    typed: &TypedSolution,
) -> Result<Response, AppError> {
    match refused {
        EditSolutionError::ConsentNotCurrent => Ok(site_pages::accept_privacy_notice_first()),
        EditSolutionError::Blocked => {
            tracing::info!(%member_id, "a Blocked Member's edit of a Solution was refused");
            at_stored_name(state, number, member_id, edit_outcome::blocked).await
        }
        EditSolutionError::NoSolution => Ok(edit_outcome::no_solution(number)),
        EditSolutionError::Hidden => {
            at_stored_name(state, number, member_id, edit_outcome::hidden).await
        }
        EditSolutionError::Refused(error) => {
            at_stored_name(state, number, member_id, |number, name| {
                edit_outcome::refused(number, name, &error, typed)
            })
            .await
        }
        EditSolutionError::TagCapReached(reached) => {
            tracing::info!(%member_id, number, "an edit of a Solution was refused by the cap on new Tags");
            at_stored_name(state, number, member_id, |number, name| {
                edit_outcome::tag_cap_reached(number, name, reached, typed)
            })
            .await
        }
        EditSolutionError::NoMember => Ok(edit_outcome::log_in_first(number)),
        EditSolutionError::Repository(error) => Err(error.into()),
    }
}

/// The page of a refused edit, named by the **Solution's** name as stored, which the refusal left
/// as it was; read as `member_id` sees it, so a **Hidden** Solution of theirs is found. A
/// **Blocked** Member is refused before the Solution is looked for, so theirs or not, any they may
/// see names the page. With none, it is the bare number, which renders the `404` page.
async fn at_stored_name(
    state: &AppState,
    number: i64,
    member_id: MemberId,
    page: impl FnOnce(i64, &str) -> Response,
) -> Result<Response, AppError> {
    let solution = infrastructure::by_number(&state.pool, number, Some(member_id)).await?;
    Ok(solution.map_or_else(
        || edit_outcome::no_solution(number),
        |solution| page(number, &solution.name),
    ))
}

/// The logged-in Member removes a Solution they posted, which is erased at once, then the browser
/// is sent to the home page.
///
/// The "Sí, eliminar" of the confirmation page is a plain HTML form that posts here with no
/// fields, so every answer but a cross-site request, or a number that is not one, is a `303`.
/// The Solution's row, its Votes, every statement that it addresses a Problem, whoever made it, and
/// the Reports about it are deleted for good, whether or not it is Hidden. A record with none of its
/// content is kept, so its number is never given again and it still counts toward the posting
/// caps; its address answers the `404` of a number never assigned from then on. The record does
/// not hold the Repository, which may be posted again at once, as a new Solution. Neither consent
/// to the Privacy notice in force nor the absence of a block is asked: a Blocked Member and one on
/// an older consent remove too.
///
/// The Solution was removed, or this Member removed it a moment before, as when the button is
/// pressed twice: `Location` is the home page, `/`, with an `aviso` of `HomePageNotice`. Nobody is
/// logged in: `/entrar?destino=solucion-<number>`. No Solution this Member posted has the number,
/// as when someone else posted it or it was removed long enough ago that its record no longer names
/// them: `/soluciones/<number>`, which shows the Solution if they may see it and renders the `404`
/// page otherwise. Nothing changes on any refusal.
#[utoipa::path(
    post,
    path = "/{number}/remove",
    tag = "solutions",
    operation_id = "removeSolution",
    security((), ("sessionCookie" = [])),
    params(("number" = i64, Path, description = "The Solution's public number, from 1")),
    responses(
        (
            status = SEE_OTHER,
            description = "The Solution was removed, or already was by this Member, and \
                           `Location` is the home page with an `aviso`; or nothing \
                           changed and `Location` is the login page or `/soluciones/<number>`.",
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
async fn remove_solution(
    State(state): State<AppState>,
    member: Option<CurrentMember>,
    number: Result<Path<String>, PathRejection>,
) -> Result<Response, AppError> {
    let number = number_in_path(number).ok_or(AppError::NoSolution)?;
    let Some(CurrentMember(member)) = member else {
        return Ok(removal_outcome::log_in_first(number));
    };
    let member_id = member.id();
    let solutions = PgSolutionRepository::new(&state.pool);
    let remover = Remover::Poster(member_id);
    let now = OffsetDateTime::now_utc();
    let removal =
        application::remove_solution(&solutions, &state.image_store, number, remover, now).await;
    match removal {
        Ok(SolutionRemoved::Removed(removed)) => {
            // The number and the counts, never the name, the text or the Repository: the log is
            // not a copy of what was erased (ADR 0022).
            tracing::info!(
                %member_id,
                number,
                votes = removed.votes,
                statements = removed.statements,
                reports = removed.reports,
                images = removed.images.len(),
                "a Member removed a Solution"
            );
            Ok(removal_outcome::removed())
        }
        Ok(SolutionRemoved::AlreadyRemoved) => Ok(removal_outcome::removed()),
        Err(RemoveSolutionError::NoSolution) => Ok(removal_outcome::no_solution(number)),
        Err(RemoveSolutionError::NoMember) => Ok(removal_outcome::log_in_first(number)),
        Err(RemoveSolutionError::Repository(error)) => Err(error.into()),
    }
}
