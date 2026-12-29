//! Where the browser is sent after a **Member** saved the edit form of a **Solution** they posted
//! (spec #333), in the shape of a **Problem's** edit.
//!
//! The form is a plain HTML one, so every answer is a `303` to a page of the site. A refusal sent
//! back to the edit page names why with a code of [`SolutionEditPageError`] and carries what was typed
//! (`typed_in_query.rs`), and the page is named by its current address, number and slug as stored,
//! since the redirect from a bare number drops the query string.

use axum::response::Response;
use domain::problems::{PostNumber, TagCapReached};
use domain::solutions::application::{EditedSolution, SolutionFormError};

use super::address::{solution_number_path, solution_path};
use super::outcome_codes::{
    SolutionEditPageError, SolutionFormCode, SolutionNoticeCode, SolutionPageError,
    SolutionPageNotice,
};
use super::refused_fields::RefusedFields;
use super::requests::TypedSolution;
use crate::http::redirect::{see_other, see_other_with_code};
use crate::http::site_pages::log_in_to_return_to;
use crate::problems::HiddenPostCode;

/// The page of the **Solution**, slug from its name as stored now, which says the changes were
/// saved: they were, or there was nothing to change.
pub fn saved(solution: &EditedSolution) -> Response {
    let page = solution_path(solution.number, &solution.name);
    see_other_with_code(&page, SolutionPageNotice::Post(SolutionNoticeCode::Edited))
}

/// To the login page, which then leads back to the **Solution's** page: nobody is logged in.
pub fn log_in_first(number: i64) -> Response {
    log_in_to_return_to(PostNumber::solution(number))
}

/// To the page of the number, which shows the **Solution** if the **Member** may see it and
/// renders the `404` page otherwise: none they posted has it.
pub fn no_solution(number: i64) -> Response {
    see_other(solution_number_path(number))
}

/// The edit page of the **Solution** numbered `number` and named `name` as stored, which says the
/// **Member** is **Blocked** and whom to write to.
pub fn blocked(number: i64, name: &str) -> Response {
    see_other_with_code(
        &edit_page_path(number, name),
        SolutionEditPageError::Form(SolutionFormCode::Blocked),
    )
}

/// The edit page with what was `typed`, naming the rule it breaks.
pub fn refused(
    number: i64,
    name: &str,
    error: &SolutionFormError,
    typed: &TypedSolution,
) -> Response {
    back_to_the_form(number, name, error.into(), typed)
}

/// The edit page with what was `typed`, which says the **Tags** the edit would create pass the cap
/// on new Tags and how many hours until they fit.
pub fn tag_cap_reached(
    number: i64,
    name: &str,
    reached: TagCapReached,
    typed: &TypedSolution,
) -> Response {
    back_to_the_form(number, name, reached.into(), typed)
}

/// The **Solution's** page, which says a **Hidden** **Solution** cannot be edited.
pub fn hidden(number: i64, name: &str) -> Response {
    let page = solution_path(number, name);
    see_other_with_code(&page, SolutionPageError::Edit(HiddenPostCode::NotEditable))
}

fn back_to_the_form(
    number: i64,
    name: &str,
    refused: RefusedFields,
    typed: &TypedSolution,
) -> Response {
    let form = edit_page_path(number, name);
    refused.sent_back(&form, SolutionEditPageError::Fields, typed)
}

/// `/soluciones/<number>-<slug>/editar`, the edit page of the **Solution**.
fn edit_page_path(number: i64, name: &str) -> String {
    format!("{}/editar", solution_path(number, name))
}
