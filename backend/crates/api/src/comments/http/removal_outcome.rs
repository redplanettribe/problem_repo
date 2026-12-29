//! Where the browser is sent after a **Member** pressed "Sí, eliminar" on a **Comment** they posted
//! (spec #480, "Removing").
//!
//! The confirmation page is a plain HTML form, so every answer is a `303` to a page of the site.

use axum::response::Response;

use super::address::{THREAD, comment_number_path};
use super::outcome_codes::CommentNoticeCode;
use super::writing_outcome::ThreadPageAddress;
use crate::http::redirect::see_other;
use crate::http::site_pages::HOME_PAGE;

/// To the thread the **Comment** was removed from, on `page`, whose head says that it was: now, or by
/// an earlier press.
pub fn removed_from(page: &ThreadPageAddress) -> Response {
    see_other(format!(
        "{}{THREAD}",
        page.saying(CommentNoticeCode::Removed)
    ))
}

/// To the home page: the **Comment** was removed, and the **Member** sees no thread to go back to, as
/// when somebody else's **Post** was **Hidden** meanwhile.
pub fn removed_with_no_thread() -> Response {
    see_other(HOME_PAGE.to_owned())
}

/// To the `404` page: the **Member** posted no **Comment** with the number.
pub fn no_comment(number: i64) -> Response {
    see_other(comment_number_path(number))
}
