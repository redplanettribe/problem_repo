//! Where the browser is sent after it sent a **Report** (spec #202).
//!
//! The form is a plain HTML one, so every answer is a `303` to a page of the site, and a
//! refusal names why with a short code in the query string. The page picks the Spanish copy for
//! the code. Nothing the person typed travels in a URL, so the form comes back empty.

use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use domain::reports::ReportError;

use crate::problems::{problem_number_path, problem_path};

/// The **Problem** a **Report** is about: what its address is built from.
pub struct ReportedProblem<'a> {
    /// Its public number (ADR 0018).
    pub number: i64,
    /// Its title, which the slug of its address is derived from.
    pub title: &'a str,
}

/// To the **Problem's** page, which thanks the person: the site received the **Report**,
/// whether it was stored or not.
pub fn received(problem: &ReportedProblem<'_>) -> Response {
    let page = problem_path(problem.number, problem.title);
    see_other(format!("{page}?aviso=reporte"))
}

/// Back to the **Report** form, naming the rule what was typed breaks.
pub fn refused(problem: &ReportedProblem<'_>, error: ReportError) -> Response {
    let outcome = match error {
        ReportError::NoReason => "motivo",
        ReportError::TextTooLong => "largo",
        ReportError::InvalidReplyAddress => "correo",
    };
    let page = problem_path(problem.number, problem.title);
    see_other(format!("{page}/reportar?error={outcome}"))
}

/// Back to the **Report** form: the client already sent as many **Reports** as its cap
/// allows, so nothing was stored.
pub fn too_many(problem: &ReportedProblem<'_>) -> Response {
    let page = problem_path(problem.number, problem.title);
    see_other(format!("{page}/reportar?error=limite"))
}

/// To the page of the number the **Report** named, which renders the `404` page: no visible
/// **Problem** has it, so one hidden while the form was open looks like one that never
/// existed.
pub fn no_problem(number: i64) -> Response {
    see_other(problem_number_path(number))
}

fn see_other(location: String) -> Response {
    (StatusCode::SEE_OTHER, [(header::LOCATION, location)]).into_response()
}
