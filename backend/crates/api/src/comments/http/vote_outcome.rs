//! Where the browser is sent after a **Member** pressed the pill of a **Comment** (spec #516, "After
//! pressing the pill").
//!
//! The pill is a plain HTML form, so every answer is a `303` to a page of the site: the page of the
//! thread that holds the **Comment**, at it, or at the head of the thread when the **Member** is
//! **Blocked**. The address is built from the **Post**, the order and the page worked out here, never
//! taken from the request, so it cannot become an open redirect.

use axum::response::Response;

use super::address::{THREAD, comment_fragment, comment_number_path};
use super::outcome_codes::CommentCode;
use super::writing_outcome::ThreadPageAddress;
use crate::http::redirect::see_other;

/// To the **Comment** numbered `number`, on `page`: the **Vote** was cast or withdrawn, or already was,
/// which the pill itself says.
pub fn voted(page: &ThreadPageAddress, number: i64) -> Response {
    see_other(format!("{}{}", page.path(), comment_fragment(number)))
}

/// To the head of the thread on `page`, which says that the **Member** is **Blocked** and whom to write
/// to.
pub fn blocked(page: &ThreadPageAddress) -> Response {
    let address = page.refusing(CommentCode::VoteBlocked);
    see_other(format!("{address}{THREAD}"))
}

/// To the `404` page: no **Comment** anyone can read has the number, which looks the same for one
/// **Hidden** while the page was open and for a number never given.
pub fn no_comment(number: i64) -> Response {
    see_other(comment_number_path(number))
}
