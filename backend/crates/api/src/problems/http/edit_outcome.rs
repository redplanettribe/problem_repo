//! Where the browser is sent after a **Member** saved the edit form of a **Problem** they
//! posted (spec #249).
//!
//! The form is a plain HTML one, so every answer is a `303` to a page of the site. A refusal
//! sent back to the edit page names why with the posting form's codes, and the page is named by
//! its current address, number and slug as stored: the page's own redirect from a bare number
//! drops the query string, and the code with it. Nothing the Member typed travels in a URL.

use axum::response::Response;
use domain::problems::ProblemError;
use domain::problems::application::EditedProblem;

use super::address::{problem_number_path, problem_path};
use super::posting_outcome::refusal_code;
use crate::http::redirect::see_other;

/// The page of the **Problem**, slug from its title as stored now, which says the changes
/// were saved: they were, or there was nothing to change.
pub fn saved(problem: &EditedProblem) -> Response {
    let page = problem_path(problem.number, &problem.title);
    see_other(format!("{page}?aviso=editado"))
}

/// To the login page, which then leads back to the **Problem's** page: nobody is logged in.
pub fn log_in_first(number: i64) -> Response {
    see_other(format!("/entrar?destino=problema-{number}"))
}

/// The edit page of the **Problem** numbered `number` and titled `title` as stored, which says
/// the **Member** is **Blocked** and whom to write to.
pub fn blocked(number: i64, title: &str) -> Response {
    back_to_edit_page(number, title, "bloqueado")
}

/// The edit page, naming the rule what was typed breaks.
pub fn refused(number: i64, title: &str, error: ProblemError) -> Response {
    back_to_edit_page(number, title, refusal_code(error))
}

/// The edit page, which links to the **Problem** numbered `duplicate`: the **Member** posted
/// that one with the same title and description.
pub fn duplicate(number: i64, title: &str, duplicate: i64) -> Response {
    let page = edit_page(number, title);
    see_other(format!("{page}?error=duplicado&numero={duplicate}"))
}

/// The **Problem's** page, which says a **Hidden** **Problem** cannot be edited.
pub fn hidden(number: i64, title: &str) -> Response {
    let page = problem_path(number, title);
    see_other(format!("{page}?error=edicion-oculto"))
}

/// To the page of the number, which shows the **Problem** if anyone may see it and renders
/// the `404` page otherwise: no **Problem** the **Member** posted has it.
pub fn no_problem(number: i64) -> Response {
    see_other(problem_number_path(number))
}

/// `/problemas/<number>-<slug>/editar`, the edit page of the **Problem**.
fn edit_page(number: i64, title: &str) -> String {
    format!("{}/editar", problem_path(number, title))
}

fn back_to_edit_page(number: i64, title: &str, outcome: &str) -> Response {
    let page = edit_page(number, title);
    see_other(format!("{page}?error={outcome}"))
}
