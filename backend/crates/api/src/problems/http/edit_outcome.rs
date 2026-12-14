//! Where the browser is sent after a **Member** saved the edit form of a **Problem** they
//! posted (spec #249).
//!
//! The form is a plain HTML one, so every answer is a `303` to a page of the site. A refusal
//! sent back to the edit page names why with the posting form's codes, and the page is named by
//! its current address, number and slug as stored: the page's own redirect from a bare number
//! drops the query string, and the code with it. Nothing else the Member typed travels in a
//! URL but a **Tag** out of shape, as for posting.

use axum::response::Response;
use domain::problems::application::EditedProblem;
use domain::problems::{CategoryError, ProblemError, TagCapReached, TagError};

use super::address::problem_path;
use super::posting_outcome::{category_refusal_code, refusal_code, tag_cap_code, tag_refusal};
use crate::http::redirect::see_other;

// Nobody logged in, and no Problem this Member posted, are answered as for a removal.
pub use super::removal_outcome::{log_in_first, no_problem};

/// The page of the **Problem**, slug from its title as stored now, which says the changes
/// were saved: they were, or there was nothing to change.
pub fn saved(problem: &EditedProblem) -> Response {
    let page = problem_path(problem.number, &problem.title);
    see_other(format!("{page}?aviso=editado"))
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

/// The edit page, naming the rule the choice of **Categories** breaks.
pub fn categories_refused(number: i64, title: &str, error: CategoryError) -> Response {
    back_to_edit_page(number, title, category_refusal_code(error))
}

/// The edit page, naming the rule the **Tags** break, and the first **Tag** out of shape.
pub fn tags_refused(number: i64, title: &str, error: &TagError) -> Response {
    back_to_edit_page(number, title, &tag_refusal(error))
}

/// The edit page, which links to the **Problem** numbered `duplicate`: the **Member** posted
/// that one with the same title and description.
pub fn duplicate(number: i64, title: &str, duplicate: i64) -> Response {
    let page = edit_page(number, title);
    see_other(format!("{page}?error=duplicado&numero={duplicate}"))
}

/// The edit page, which says the **Tags** the edit would create pass the cap on new Tags and
/// how many hours until they fit.
pub fn tag_cap_reached(number: i64, title: &str, reached: TagCapReached) -> Response {
    back_to_edit_page(number, title, &tag_cap_code(reached))
}

/// The **Problem's** page, which says a **Hidden** **Problem** cannot be edited.
pub fn hidden(number: i64, title: &str) -> Response {
    let page = problem_path(number, title);
    see_other(format!("{page}?error=edicion-oculto"))
}

/// `/problemas/<number>-<slug>/editar`, the edit page of the **Problem**.
fn edit_page(number: i64, title: &str) -> String {
    format!("{}/editar", problem_path(number, title))
}

fn back_to_edit_page(number: i64, title: &str, outcome: &str) -> Response {
    let page = edit_page(number, title);
    see_other(format!("{page}?error={outcome}"))
}
