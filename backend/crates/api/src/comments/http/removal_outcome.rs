//! Where the browser is sent after a **Member** pressed "Sí, eliminar" on a **Comment** they posted
//! (spec #480, "Removing").
//!
//! The confirmation page is a plain HTML form, so every answer is a `303` to a page of the site.

use axum::response::Response;

use super::address::{THREAD, comment_number_path, own_comments_path};
use super::outcome_codes::{CommentNoticeCode, OwnCommentsPageNotice};
use super::writing_outcome::ThreadPageAddress;
use crate::http::redirect::{see_other, see_other_with_code};

/// To the thread the **Comment** was removed from, on `page`, whose head says that it was: now, or by
/// an earlier press.
pub fn removed_from(page: &ThreadPageAddress) -> Response {
    see_other(format!(
        "{}{THREAD}",
        page.saying(CommentNoticeCode::Removed)
    ))
}

/// To page `page` of the **Member's** own list, which says that the **Comment** was removed, as the thread
/// does.
pub fn removed_from_the_list(page: i64) -> Response {
    see_other_with_code(&own_comments_path(page), OwnCommentsPageNotice::Removed)
}

/// To the `404` page: the **Member** posted no **Comment** with the number.
pub fn no_comment(number: i64) -> Response {
    see_other(comment_number_path(number))
}
