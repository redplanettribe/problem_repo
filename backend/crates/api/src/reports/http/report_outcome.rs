//! Where the browser is sent after it sent a **Report** (spec #202), about a **Problem** or a
//! **Solution** (spec #333).
//!
//! The form is a plain HTML one, so every answer is a `303` to a page of the site, and a
//! refusal names why with a code of [`ReportPageError`] in the query string. The page picks the
//! Spanish copy for the code. Nothing the person typed travels in a URL, so the form comes back
//! empty.
//!
//! `page` is the path of the page of the post the **Report** is about.

use axum::response::Response;
use domain::problems::PostKind;
use domain::reports::ReportError;

use super::outcome_codes::ReportPageError;
use crate::http::redirect::{see_other, see_other_with_code};
use crate::problems::{ProblemPageNotice, problem_number_path};
use crate::solutions::solution_number_path;

/// To the post's page, which thanks the person: the site received the **Report**, whether it
/// was stored or not.
pub fn received(kind: PostKind, page: &str) -> Response {
    match kind {
        PostKind::Problem => see_other_with_code(page, ProblemPageNotice::Reported),
        // The page of a Solution has no set of codes yet (spec #388).
        PostKind::Solution => see_other(format!("{page}?aviso=reporte")),
    }
}

/// Back to the **Report** form, naming the rule what was typed breaks.
pub fn refused(page: &str, error: ReportError) -> Response {
    back_to_form(page, error.into())
}

/// Back to the **Report** form: the client already sent as many **Reports** as its cap
/// allows, so nothing was stored.
pub fn too_many(page: &str) -> Response {
    back_to_form(page, ReportPageError::TooMany)
}

fn back_to_form(page: &str, error: ReportPageError) -> Response {
    see_other_with_code(&format!("{page}/reportar"), error)
}

/// To the page of the number the **Report** named, which renders the `404` page: no visible
/// post of the `kind` has it, so one hidden while the form was open looks like one that never
/// existed.
pub fn no_post(kind: PostKind, number: i64) -> Response {
    see_other(match kind {
        PostKind::Problem => problem_number_path(number),
        PostKind::Solution => solution_number_path(number),
    })
}
