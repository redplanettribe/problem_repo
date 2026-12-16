//! Where the browser is sent after a **Member** saved the edit form of a **Solution** they posted
//! (spec #333), in the shape of a **Problem's** edit.
//!
//! The form is a plain HTML one, so every answer is a `303` to a page of the site. A refusal sent
//! back to the edit page names why with the codes of posting a **Solution**, and the page is named
//! by its current address, number and slug as stored, since the redirect from a bare number drops
//! the query string. Nothing typed travels back in a URL.

use axum::response::Response;
use domain::solutions::SolutionError;
use domain::solutions::application::EditedSolution;

use super::address::{solution_number_path, solution_path};
use super::proposing_outcome::text_refusal_code;
use crate::http::redirect::see_other;

// A consent to an older Privacy notice is answered as for posting.
pub use super::proposing_outcome::accept_privacy_notice_first;

/// The page of the **Solution**, slug from its name as stored now, which says the changes were
/// saved: they were, or there was nothing to change.
pub fn saved(solution: &EditedSolution) -> Response {
    let page = solution_path(solution.number, &solution.name);
    see_other(format!("{page}?aviso=editado"))
}

/// To the login page, which then leads back to the **Solution's** page: nobody is logged in.
pub fn log_in_first(number: i64) -> Response {
    see_other(format!("/entrar?destino=solucion-{number}"))
}

/// To the page of the number, which shows the **Solution** if the **Member** may see it and
/// renders the `404` page otherwise: none they posted has it.
pub fn no_solution(number: i64) -> Response {
    see_other(solution_number_path(number))
}

/// The edit page of the **Solution** numbered `number` and named `name` as stored, which says the
/// **Member** is **Blocked** and whom to write to.
pub fn blocked(number: i64, name: &str) -> Response {
    back_to_edit_page(number, name, "bloqueado")
}

/// The edit page, naming the rule what was typed breaks.
pub fn refused(number: i64, name: &str, error: SolutionError) -> Response {
    back_to_edit_page(number, name, text_refusal_code(error))
}

/// The **Solution's** page, which says a **Hidden** **Solution** cannot be edited.
pub fn hidden(number: i64, name: &str) -> Response {
    let page = solution_path(number, name);
    see_other(format!("{page}?error=edicion-oculto"))
}

fn back_to_edit_page(number: i64, name: &str, error: &str) -> Response {
    let page = solution_path(number, name);
    see_other(format!("{page}/editar?error={error}"))
}
