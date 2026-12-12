use std::net::SocketAddr;

use axum::Form;
use axum::extract::rejection::{FormRejection, PathRejection};
use axum::extract::{ConnectInfo, Path, State};
use axum::http::HeaderMap;
use axum::response::Response;
use domain::reports::TypedReport;
use domain::reports::application::{self, ReportReceived, SendReportError};
use time::OffsetDateTime;
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use super::report_outcome::{self, ReportedProblem};
use super::requests::ReportForm;
use crate::app::AppState;
use crate::http::client::Client;
use crate::http::error::{AppError, ProblemDetails};
use crate::problems::{self, problem_number, problem_path};
use crate::reports::infrastructure::PgReportRepository;

/// The feature's routes, relative to where `app` nests the Problems' routes, with their
/// OpenAPI paths: a **Report** hangs from the **Problem** it is about.
pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new().routes(routes!(send_report))
}

/// Tells the Operator that a Problem should not be on the site, by storing a Report and
/// emailing it to them, then sends the browser back to the Problem's page.
///
/// A plain HTML form posts here, logged in or not, so every answer but a malformed or
/// cross-site request, or a number that is not one, is a `303`. Nothing stored identifies who
/// sent it: only what was typed, the client it came from and when it arrived. A stored Report
/// is emailed to the Operator, answered at the reply address when one was given; an email that
/// fails is logged and changes nothing in the answer. Once the whole site has stored 30
/// Reports in an hour or 100 in a day, the next ones are stored and not emailed until the
/// window rolls over; the one that filled the cap warned the Operator. A Report the site
/// received is answered `303` to the Problem's page with `aviso=reporte`, and so is one
/// that fills the honeypot, which is discarded, and a second one of the same Problem from the
/// same client within 24 hours, which is not stored twice. A refusal is answered `303` to the
/// form, `/problemas/<number>-<slug>/reportar`, with why in the query string: `error=motivo`
/// (no reason picked), `error=largo` (the text is over 1,000 characters), `error=correo`
/// (the reply address is not an email address), or `error=limite` (the client already sent 3
/// Reports in the last hour or 10 in the last day, and nothing was stored). A number no
/// visible Problem has is answered `303` to `/problemas/<number>`, which renders the `404`
/// page.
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
                           `aviso=reporte`; or it was refused and `Location` is the Report \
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
        .and_then(|Path(number)| problem_number(&number))
        .ok_or(AppError::NoProblem)?;
    let Form(form) = form?;
    // As nobody, so a Hidden Problem is no Problem here, even to the Member who posted it.
    let Some(problem) = problems::by_number(&state.pool, number, None).await? else {
        return Ok(report_outcome::no_problem(number));
    };
    let reported = ReportedProblem {
        number: problem.number,
        title: &problem.title,
    };
    if !form.website.is_empty() {
        tracing::info!(number, "a Report that filled the honeypot was discarded");
        return Ok(report_outcome::received(&reported));
    }
    let typed = TypedReport {
        reason: &form.reason,
        text: &form.text,
        reply_address: &form.reply_address,
    };
    let client = Client::resolve(peer.ip(), &headers).to_string();
    let reports = PgReportRepository::new(&state.pool);
    let reported_problem = application::ReportedProblem {
        id: problem.id,
        number: problem.number,
        address: format!(
            "{}{}",
            state.public_origin,
            problem_path(problem.number, &problem.title)
        ),
    };
    let now = OffsetDateTime::now_utc();
    let received = application::send_report(
        &reports,
        &state.email_sender,
        &reported_problem,
        typed,
        &client,
        now,
    )
    .await;
    answer(received, &reported)
}

/// Logs what became of the **Report** and where the browser goes next.
fn answer(
    received: Result<ReportReceived, SendReportError>,
    reported: &ReportedProblem<'_>,
) -> Result<Response, AppError> {
    let number = reported.number;
    match received {
        Ok(ReportReceived::Stored) => {
            tracing::info!(number, "a Report was stored");
            Ok(report_outcome::received(reported))
        }
        Ok(ReportReceived::StoredFillingSiteCap(cap)) => {
            tracing::warn!(
                number,
                limit = cap.limit(),
                window_hours = cap.window().whole_hours(),
                "a Report filled the site-wide cap; later ones are stored and not emailed"
            );
            Ok(report_outcome::received(reported))
        }
        Ok(ReportReceived::StoredOverSiteCap) => {
            tracing::info!(
                number,
                "a Report was stored and not emailed: the site is over its cap"
            );
            Ok(report_outcome::received(reported))
        }
        Ok(ReportReceived::Repeat) => Ok(report_outcome::received(reported)),
        Err(SendReportError::Refused(error)) => Ok(report_outcome::refused(reported, error)),
        Err(SendReportError::TooMany) => Ok(report_outcome::too_many(reported)),
        Err(SendReportError::Repository(error)) => Err(error.into()),
    }
}
