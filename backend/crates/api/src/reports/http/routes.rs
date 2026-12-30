use std::net::SocketAddr;

use axum::Form;
use axum::extract::rejection::{FormRejection, PathRejection};
use axum::extract::{ConnectInfo, Path, State};
use axum::http::HeaderMap;
use axum::response::Response;
use domain::comments::ThreadOrder;
use domain::problems::{PostId, PostKind};
use domain::reports::application::{self, ReportReceived, SendReportError};
use domain::reports::{Reported, ReportedComment, ReportedPost, TypedReport};
use time::OffsetDateTime;
use utoipa::OpenApi;
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use super::outcome_codes::ReportPageError;
use super::report_outcome;
use super::requests::ReportForm;
use crate::app::AppState;
use crate::comments::{comment_path, comment_seen_by};
use crate::http::client::Client;
use crate::http::error::{AppError, ProblemDetails};
use crate::http::redirect::see_other;
use crate::members::CurrentMember;
use crate::problems::{self, post_number, post_path, problem_path};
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

/// The route of a **Report** about a **Comment**, relative to where `app` nests the Comments' own
/// routes: its number alone names it (ADR 0029).
pub fn comment_routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new().routes(routes!(send_comment_report))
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
/// Reports about Solutions and about Comments count toward the same caps.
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
    let page = problem_path(number, &problem.title);
    let subject = Subject::post(&state, PostId::problem(problem.id), number, page);
    let client = Client::resolve(peer.ip(), &headers);
    receive(&state, &subject, &form, &client).await
}

/// Tells the Operator that a Solution should not be on the site, by storing a Report and
/// emailing it to them, then sends the browser back to the Solution's page.
///
/// The form, its rules, its caps and its answers are those of a Report about a Problem, and the
/// Reports about both kinds, and those about Comments, are counted together: 3 in an hour and 10 in
/// a day from one client, and the whole site's 30 in an hour and 100 in a day, past which a Report
/// is stored and not emailed. Every answer but a malformed or cross-site request, or a number that is not one, is a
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
    let page = solution_path(number, &solution.name);
    let subject = Subject::post(&state, PostId::solution(solution.id), number, page);
    let client = Client::resolve(peer.ip(), &headers);
    receive(&state, &subject, &form, &client).await
}

/// Tells the Operator that a Comment, a Reply or not, should not be on the site, by storing a Report
/// and emailing it to them, then sends the browser back to the Comment.
///
/// The form, its rules, its caps and its answers are those of a Report about a Problem, and the
/// Reports about posts of both kinds and about Comments are counted together. The email says which
/// Comment it is, by its number and its address, and never what the Comment says. Every answer but a
/// malformed or cross-site request, or a number that is not one, is a `303`, logged in or not, and
/// nothing stored identifies who sent it. A Report the site received is answered to the page of the
/// thread that holds the Comment for the person asking, at the Comment, with an `aviso` of
/// `ProblemPageNotice` or of `SolutionPageNotice`, by the kind of its post; that page is the one thing
/// the session is read for. So is one that fills the honeypot, which is discarded, and a second one
/// of the same Comment from the same client within 24 hours, which is not stored twice.
///
/// The checks run in the order of a Report about a Problem. No Comment that anyone may see has the
/// number, since it was never given, or the Comment was removed, or it or its post is Hidden: `303`
/// to `/comentarios/<number>`, which renders the `404` page whichever it was. A refusal is answered
/// to the form, `/problemas/<number>-<slug>/comentarios/<number>/reportar` or the same under
/// `/soluciones/`, with an `error` of `ReportPageError` and, after it, what was sent in the form's
/// fields that are not empty, by their names here, for the page to fill them in again. When the
/// address would pass 28 KiB, the longest texts are left out, no more of them than needed, and it
/// ends with `incompleto=1`.
#[utoipa::path(
    post,
    path = "/{number}/reports",
    tag = "reports",
    operation_id = "sendCommentReport",
    security((), ("sessionCookie" = [])),
    params(("number" = i64, Path, description = "The Comment's public number, from 1")),
    request_body(content = ReportForm, content_type = "application/x-www-form-urlencoded"),
    responses(
        (
            status = SEE_OTHER,
            description = "The Report was received and `Location` is the Comment in its thread, \
                           with an `aviso`; or it was refused and `Location` is the Report \
                           form with an `error`; or no visible Comment has the number and \
                           `Location` is `/comentarios/<number>`.",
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
            description = "The number is not one a Comment could have",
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
async fn send_comment_report(
    State(state): State<AppState>,
    member: Option<CurrentMember>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    number: Result<Path<String>, PathRejection>,
    form: Result<Form<ReportForm>, FormRejection>,
) -> Result<Response, AppError> {
    let number = number
        .ok()
        .and_then(|Path(number)| post_number(&number))
        .ok_or(AppError::NoComment)?;
    let Form(form) = form?;
    // As nobody, as for a post, so a Hidden Comment is none here, even to its own Member.
    let Some(seen) = comment_seen_by(&state.pool, number, None).await? else {
        return Ok(report_outcome::no_comment(number));
    };
    // The thread is paged for whoever reads it, so the way back is worked out for this Member.
    let reader = member.map(|CurrentMember(member)| member.id());
    let page = seen
        .page_for(&state.pool, reader, ThreadOrder::default())
        .await?;
    let post_page = post_path(seen.comment.post, &seen.post_title);
    let address = comment_path(&post_page, number);
    let subject = Subject {
        reported: Reported::Comment(ReportedComment {
            id: seen.comment.id,
            number,
            address: absolute(&state, &address),
            post: ReportedPost {
                id: seen.post,
                number: seen.comment.post.number,
                address: absolute(&state, &post_page),
            },
        }),
        thanks: report_outcome::thanks_at_comment(seen.post.kind, &post_page, page, number),
        address,
    };
    let client = Client::resolve(peer.ip(), &headers);
    receive(&state, &subject, &form, &client).await
}

/// What a **Report** is about, found among what anyone may see, and where its sender goes next.
struct Subject {
    reported: Reported,
    /// The path of its address, which the form's hangs from.
    address: String,
    /// Where the browser goes once the site received the **Report**.
    thanks: String,
}

impl Subject {
    /// The post `id`, numbered `number` among those of its kind, whose page is at the path `page`.
    fn post(state: &AppState, id: PostId, number: i64, page: String) -> Self {
        Self {
            reported: Reported::Post(ReportedPost {
                id,
                number,
                address: absolute(state, &page),
            }),
            thanks: report_outcome::thanks_on_post(id.kind, &page),
            address: page,
        }
    }

    /// Back to the form, told why the **Report** was refused. Only the one about a **Comment** comes
    /// back with what was typed in it, `form` (ADR 0019).
    fn refused(&self, error: ReportPageError, form: &ReportForm) -> Response {
        let typed = match self.reported {
            Reported::Comment(_) => Some(form),
            Reported::Post(_) => None,
        };
        report_outcome::refused(&self.address, error, typed)
    }
}

/// The address on the site of the page at `path`, for the email to the Operator.
fn absolute(state: &AppState, path: &str) -> String {
    format!("{}{path}", state.public_origin)
}

/// Hands the **Report** `form` about `subject`, sent from `client`, to the one use case, unless it
/// filled the honeypot, and answers where the browser goes next.
async fn receive(
    state: &AppState,
    subject: &Subject,
    form: &ReportForm,
    client: &Client,
) -> Result<Response, AppError> {
    if !form.website.is_empty() {
        tracing::info!(
            kind = subject.reported.kind_name(),
            number = subject.reported.number(),
            "a Report that filled the honeypot was discarded"
        );
        return Ok(see_other(subject.thanks.clone()));
    }
    let typed = TypedReport {
        reason: &form.reason,
        text: &form.text,
        reply_address: &form.reply_address,
    };
    let received = application::send_report(
        &PgReportRepository::new(&state.pool),
        &state.email_sender,
        &subject.reported,
        typed,
        &client.to_string(),
        OffsetDateTime::now_utc(),
    )
    .await;
    answer(received, subject, form)
}

/// Logs what became of the **Report** and where the browser goes next.
fn answer(
    received: Result<ReportReceived, SendReportError>,
    subject: &Subject,
    form: &ReportForm,
) -> Result<Response, AppError> {
    let kind = subject.reported.kind_name();
    let number = subject.reported.number();
    match received {
        Ok(ReportReceived::Stored) => {
            tracing::info!(kind, number, "a Report was stored");
        }
        Ok(ReportReceived::StoredFillingSiteCap(cap)) => {
            tracing::warn!(
                kind,
                number,
                limit = cap.limit(),
                window_hours = cap.window().whole_hours(),
                "a Report filled the site-wide cap; later ones are stored and not emailed"
            );
        }
        Ok(ReportReceived::StoredOverSiteCap) => {
            tracing::info!(
                kind,
                number,
                "a Report was stored and not emailed: the site is over its cap"
            );
        }
        Ok(ReportReceived::Repeat) => {}
        Err(SendReportError::Refused(error)) => {
            return Ok(subject.refused(error.into(), form));
        }
        Err(SendReportError::TooMany) => {
            return Ok(subject.refused(ReportPageError::TooMany, form));
        }
        Err(SendReportError::Repository(error)) => return Err(error.into()),
    }
    Ok(see_other(subject.thanks.clone()))
}
