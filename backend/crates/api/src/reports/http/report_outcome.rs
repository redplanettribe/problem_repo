//! Where the browser is sent after it sent a **Report** (spec #202), about a **Problem**, a
//! **Solution** (spec #333) or a **Comment** (spec #480).
//!
//! The form is a plain HTML one, so every answer is a `303` to a page of the site, and a
//! refusal names why with a code of [`ReportPageError`] in the query string. The page picks the
//! Spanish copy for the code. Nothing the person typed travels in a URL, so the form comes back
//! empty.
//!
//! `address` is the path of what the **Report** is about: the page of a post, or the address of a
//! **Comment** that redirects to it. The form hangs from it.

use axum::response::Response;
use domain::problems::PostKind;
use domain::reports::ReportError;

use super::outcome_codes::ReportPageError;
use crate::comments::{comment_fragment, comment_number_path, thread_page_path};
use crate::http::redirect::{see_other, see_other_with_code, with_code};
use crate::problems::{ProblemPageNotice, problem_number_path};
use crate::solutions::{SolutionPageNotice, solution_number_path};

/// Where the person is thanked for a **Report** about a post of the `kind`: its page, at `page`,
/// told that the site received the **Report**, whether it was stored or not.
pub fn thanks_on_post(kind: PostKind, page: &str) -> String {
    match kind {
        PostKind::Problem => with_code(page, ProblemPageNotice::Reported),
        PostKind::Solution => with_code(page, SolutionPageNotice::Reported),
    }
}

/// Where the person is thanked for a **Report** about the **Comment** numbered `number`: at the
/// **Comment**, on the page `page` of the thread of its post, of the `kind` and at `post_page`, told
/// what [`thanks_on_post`] tells it.
pub fn thanks_at_comment(kind: PostKind, post_page: &str, page: i64, number: i64) -> String {
    let thanks = thanks_on_post(kind, &thread_page_path(post_page, page));
    format!("{thanks}{}", comment_fragment(number))
}

/// Back to the **Report** form, naming the rule what was typed breaks.
pub fn refused(address: &str, error: ReportError) -> Response {
    back_to_form(address, error.into())
}

/// Back to the **Report** form: the client already sent as many **Reports** as its cap
/// allows, so nothing was stored.
pub fn too_many(address: &str) -> Response {
    back_to_form(address, ReportPageError::TooMany)
}

fn back_to_form(address: &str, error: ReportPageError) -> Response {
    see_other_with_code(&format!("{address}/reportar"), error)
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

/// To the `404` page, as [`no_post`], for a number that no visible **Comment** has.
pub fn no_comment(number: i64) -> Response {
    see_other(comment_number_path(number))
}
