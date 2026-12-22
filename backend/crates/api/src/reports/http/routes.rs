use std::net::SocketAddr;

use axum::Form;
use axum::extract::rejection::{FormRejection, PathRejection};
use axum::extract::{ConnectInfo, Path, State};
use axum::http::HeaderMap;
use axum::response::Response;
use domain::problems::{PostId, PostKind};
use domain::reports::TypedReport;
use domain::reports::application::{self, ReportReceived, ReportedPost, SendReportError};
use time::OffsetDateTime;
use utoipa::OpenApi;
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use super::outcome_codes::ReportPageError;
use super::report_outcome;
use super::requests::ReportForm;
use crate::app::AppState;
use crate::http::client::Client;
use crate::http::error::{AppError, ProblemDetails};
use crate::problems::{self, post_number, problem_path};
use crate::reports::infrastructure::PgReportRepository;
use crate::solutions::{self, solution_path};

/// The outcome codes the feature's pages can receive, which no route returns: they travel in a
/// `Location`, and the site types its copy with them (ADR 0028).
#[derive(OpenApi)]
#[openapi(components(schemas(ReportPageError)))]
struct OutcomeCodes;

/// The route of a **Report** about a **Problem**, relative to where `app` nests the Problems'
/// routes, with its OpenAPI path: a **Report** hangs from the post it is about.
pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::with_openapi(OutcomeCodes::openapi()).routes(routes!(send_report))
}

/// The route of a **Report** about a **Solution**, relative to where `app` nests the Solutions'
/// own routes.
pub fn solution_routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new().routes(routes!(send_solution_report))
}

/// Tells the Operator that a Problem should not be on the site, by storing a Report and
/// emailing it to them, then sends the browser back to the Problem's page.
///
/// A plain HTML form posts here, logged in or not, so every answer but a malformed or cross-site
/// request, or a number that is not one, is a `303`. Nothing stored identifies who sent it: only
/// what was typed, the client it came from and when it arrived. A stored Report is emailed to the
/// Operator, answered at the reply address when one was given; an email that fails is logged and
/// changes nothing in the answer. Once the whole site has stored 30 Reports in an hour or 100 in a
/// day, the next ones are stored and not emailed until the window rolls over; the one that filled
/// the cap warned the Operator. A Report the site received is answered `303` to the Problem's page
/// with an `aviso` of `ProblemPageNotice`, and so is one that fills the honeypot, which is
/// discarded, and a second
/// one of the same Problem from the same client within 24 hours, which is not stored twice.
/// Reports about Solutions count toward the same caps.
///
/// The checks run in this order, and the first that fails answers; nothing is stored on any
/// refusal. No visible Problem has the number: `303` to `/problemas/<number>`, which renders the
/// `404` page. The honeypot. Then the reason, the text, the reply address and the client's cap,
/// each answered `303` to the form, `/problemas/<number>-<slug>/reportar`, with an `error` of
/// `ReportPageError`. Last, the second Report of the same Problem.
#[utoipa::path(
    post,
    path = "/{number}/reports",
    tag = "reports",
    operation_id = "sendReport",
    params(("number" = i64, Path, description = "The Problem's public number, from 1")),
    request_body(content = ReportForm, content_type = "application/x-www-form-urlencoded"),
    responses(
        (
            status = SEE_OTHER,
            description = "The Report was received and `Location` is the Problem's page with \
                           an `aviso`; or it was refused and `Location` is the Report \
                           form with an `error`; or no visible Problem has the number and \
                           `Location` is `/problemas/<number>`.",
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
async fn send_report(
    State(state): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    number: Result<Path<String>, PathRejection>,
    form: Result<Form<ReportForm>, FormRejection>,
) -> Result<Response, AppError> {
    let number = number
        .ok()
        .and_then(|Path(number)| post_number(&number))
        .ok_or(AppError::NoProblem)?;
    let Form(form) = form?;
    // As nobody, so a Hidden Problem is no Problem here, even to the Member who posted it.
    let Some(problem) = problems::by_number(&state.pool, number, None).await? else {
        return Ok(report_outcome::no_post(PostKind::Problem, number));
    };
    let reported = VisiblePost {
        id: PostId::problem(problem.id),
        number,
        page: problem_path(number, &problem.title),
    };
    let client = Client::resolve(peer.ip(), &headers);
    receive(&state, &reported, &form, &client).await
}

/// Tells the Operator that a Solution should not be on the site, by storing a Report and
/// emailing it to them, then sends the browser back to the Solution's page.
///
/// The form, its rules, its caps and its answers are those of a Report about a Problem, and the
/// Reports about both kinds are counted together: 3 in an hour and 10 in a day from one client,
/// and the whole site's 30 in an hour and 100 in a day, past which a Report is stored and not
/// emailed. Every answer but a malformed or cross-site request, or a number that is not one, is a
/// `303`, logged in or not, and nothing stored identifies who sent it. A Report the site received
/// is answered to the Solution's page with an `aviso` of `SolutionPageNotice`, and so is one that fills the
/// honeypot, which is discarded, and a second one of the same Solution from the same client
/// within 24 hours, which is not stored twice. The checks run in the order of a Report about a
/// Problem: a number no visible Solution has is answered to `/soluciones/<number>`, which renders
/// the `404` page, and a refusal to the form, `/soluciones/<number>-<slug>/reportar`, with an
/// `error` of `ReportPageError`.
#[utoipa::path(
    post,
    path = "/{number}/reports",
    tag = "reports",
    operation_id = "sendSolutionReport",
    params(("number" = i64, Path, description = "The Solution's public number, from 1")),
    request_body(content = ReportForm, content_type = "application/x-www-form-urlencoded"),
    responses(
        (
            status = SEE_OTHER,
            description = "The Report was received and `Location` is the Solution's page with \
                           an `aviso`; or it was refused and `Location` is the Report \
                           form with an `error`; or no visible Solution has the number and \
                           `Location` is `/soluciones/<number>`.",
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
async fn send_solution_report(
    State(state): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    number: Result<Path<String>, PathRejection>,
    form: Result<Form<ReportForm>, FormRejection>,
) -> Result<Response, AppError> {
    let number = number
        .ok()
        .and_then(|Path(number)| post_number(&number))
        .ok_or(AppError::NoSolution)?;
    let Form(form) = form?;
    // As nobody, as for a Problem.
    let Some(solution) = solutions::by_number(&state.pool, number, None).await? else {
        return Ok(report_outcome::no_post(PostKind::Solution, number));
    };
    let reported = VisiblePost {
        id: PostId::solution(solution.id),
        number,
        page: solution_path(number, &solution.name),
    };
    let client = Client::resolve(peer.ip(), &headers);
    receive(&state, &reported, &form, &client).await
}

/// The **Problem** or the **Solution** a **Report** is about, found among those anyone may see.
struct VisiblePost {
    id: PostId,
    /// Its public number among the posts of its kind (ADR 0018).
    number: i64,
    /// The path of its page.
    page: String,
}

/// Hands the **Report** `form` about `post`, sent from `client`, to the one use case both kinds
/// share, unless it filled the honeypot, and answers where the browser goes next.
async fn receive(
    state: &AppState,
    post: &VisiblePost,
    form: &ReportForm,
    client: &Client,
) -> Result<Response, AppError> {
    if !form.website.is_empty() {
        tracing::info!(
            kind = post.id.kind.name(),
            number = post.number,
            "a Report that filled the honeypot was discarded"
        );
        return Ok(report_outcome::received(post.id.kind, &post.page));
    }
    let typed = TypedReport {
        reason: &form.reason,
        text: &form.text,
        reply_address: &form.reply_address,
    };
    let reported = ReportedPost {
        id: post.id,
        number: post.number,
        address: format!("{}{}", state.public_origin, post.page),
    };
    let received = application::send_report(
        &PgReportRepository::new(&state.pool),
        &state.email_sender,
        &reported,
        typed,
        &client.to_string(),
        OffsetDateTime::now_utc(),
    )
    .await;
    answer(received, post)
}

/// Logs what became of the **Report** and where the browser goes next.
fn answer(
    received: Result<ReportReceived, SendReportError>,
    post: &VisiblePost,
) -> Result<Response, AppError> {
    let kind = post.id.kind.name();
    let number = post.number;
    match received {
        Ok(ReportReceived::Stored) => {
            tracing::info!(kind, number, "a Report was stored");
            Ok(report_outcome::received(post.id.kind, &post.page))
        }
        Ok(ReportReceived::StoredFillingSiteCap(cap)) => {
            tracing::warn!(
                kind,
                number,
                limit = cap.limit(),
                window_hours = cap.window().whole_hours(),
                "a Report filled the site-wide cap; later ones are stored and not emailed"
            );
            Ok(report_outcome::received(post.id.kind, &post.page))
        }
        Ok(ReportReceived::StoredOverSiteCap) => {
            tracing::info!(
                kind,
                number,
                "a Report was stored and not emailed: the site is over its cap"
            );
            Ok(report_outcome::received(post.id.kind, &post.page))
        }
        Ok(ReportReceived::Repeat) => Ok(report_outcome::received(post.id.kind, &post.page)),
        Err(SendReportError::Refused(error)) => Ok(report_outcome::refused(&post.page, error)),
        Err(SendReportError::TooMany) => Ok(report_outcome::too_many(&post.page)),
        Err(SendReportError::Repository(error)) => Err(error.into()),
    }
}
