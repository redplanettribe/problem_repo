//! Where the browser is sent after a **Member** saved the edit form of a **Problem** they
//! posted (spec #249).
//!
//! The form is a plain HTML one, so every answer is a `303` to a page of the site. A refusal
//! sent back to the edit page names why with a code of [`ProblemEditPageError`], and the page is named by
//! its current address, number and slug as stored: the page's own redirect from a bare number
//! drops the query string, and the code with it. Nothing else the Member typed travels in a
//! URL but a **Tag** out of shape or refused, as for posting.

use axum::response::Response;
use domain::problems::application::EditedProblem;
use domain::problems::{CategoryError, ProblemError, TagCapReached, TagError};

use super::address::problem_path;
use super::outcome_codes::{
    HiddenPostCode, ProblemEditPageError, ProblemFormCode, ProblemNoticeCode, ProblemPageError,
    ProblemPageNotice, TagsCode,
};
use super::posting_outcome::{duplicate_in_query, tag_in_query, tag_wait_in_query};
use crate::http::redirect::{see_other, see_other_with_code, with_code, with_parameter};

// Nobody logged in, and no Problem this Member posted, are answered as for a removal.
pub use super::removal_outcome::{log_in_first, no_problem};

/// The page of the **Problem**, slug from its title as stored now, which says the changes
/// were saved: they were, or there was nothing to change.
pub fn saved(problem: &EditedProblem) -> Response {
    let page = problem_path(problem.number, &problem.title);
    see_other_with_code(&page, ProblemPageNotice::Post(ProblemNoticeCode::Edited))
}

/// The edit page of the **Problem** numbered `number` and titled `title` as stored, which says
/// the **Member** is **Blocked** and whom to write to.
pub fn blocked(number: i64, title: &str) -> Response {
    let error = ProblemEditPageError::Form(ProblemFormCode::Blocked);
    back_to_edit_page(number, title, error, None)
}

/// The edit page, naming the rule what was typed breaks.
pub fn refused(number: i64, title: &str, error: ProblemError) -> Response {
    back_to_edit_page(
        number,
        title,
        ProblemEditPageError::Text(error.into()),
        None,
    )
}

/// The edit page, naming the rule the choice of **Categories** breaks.
pub fn categories_refused(number: i64, title: &str, error: CategoryError) -> Response {
    let error = ProblemEditPageError::Categories(error.into());
    back_to_edit_page(number, title, error, None)
}

/// The edit page, naming the rule the **Tags** break, and the first **Tag** out of shape or
/// refused.
pub fn tags_refused(number: i64, title: &str, error: &TagError) -> Response {
    let tag = tag_in_query(error);
    back_to_edit_page(number, title, ProblemEditPageError::Tags(error.into()), tag)
}

/// The edit page, which links to the **Problem** numbered `duplicate`: the **Member** posted
/// that one with the same title and description.
pub fn duplicate(number: i64, title: &str, duplicate: i64) -> Response {
    let error = ProblemEditPageError::Form(ProblemFormCode::Duplicate);
    back_to_edit_page(number, title, error, Some(duplicate_in_query(duplicate)))
}

/// The edit page, which says the **Tags** the edit would create pass the cap on new Tags and
/// how many hours until they fit.
pub fn tag_cap_reached(number: i64, title: &str, reached: TagCapReached) -> Response {
    let error = ProblemEditPageError::Tags(TagsCode::NewTagCap);
    back_to_edit_page(number, title, error, Some(tag_wait_in_query(reached)))
}

/// The **Problem's** page, which says a **Hidden** **Problem** cannot be edited.
pub fn hidden(number: i64, title: &str) -> Response {
    let page = problem_path(number, title);
    see_other_with_code(&page, ProblemPageError::Edit(HiddenPostCode::NotEditable))
}

/// `/problemas/<number>-<slug>/editar`, the edit page of the **Problem**, told `error`.
fn back_to_edit_page(
    number: i64,
    title: &str,
    error: ProblemEditPageError,
    parameter: Option<String>,
) -> Response {
    let page = format!("{}/editar", problem_path(number, title));
    see_other(with_parameter(with_code(&page, error), parameter))
}
