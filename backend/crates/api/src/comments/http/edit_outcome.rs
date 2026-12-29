//! Where the browser is sent after a **Member** saved the edit form of a **Comment** they posted
//! (spec #480, "Editing").
//!
//! The form is a plain HTML one, so every answer is a `303` to a page of the site: saved, the page of
//! the thread that holds the **Comment**, at it, as after writing one; refused, the edit page with a
//! code of [`CommentEditPageError`] and the text typed. That page is named by its current address,
//! since the redirect from an outdated slug drops the query string.

use axum::response::Response;
use domain::problems::PostNumber;

use super::address::{comment_edit_path, comment_number_path};
use super::outcome_codes::CommentEditPageError;
use crate::http::redirect::{see_other, with_code};
use crate::http::typed_in_query::with_typed;
use crate::problems::post_path;

/// The edit page of the **Comment** numbered `number` under `post`, whose title, or name, is
/// `post_title`: it says why nothing was saved, over the `text` typed.
pub fn refused(
    post: PostNumber,
    post_title: &str,
    number: i64,
    error: CommentEditPageError,
    text: &str,
) -> Response {
    let page = comment_edit_path(&post_path(post, post_title), number);
    see_other(with_typed(&with_code(&page, error), [("text", text)], []))
}

/// To the `404` page: the **Member** posted no **Comment** with the number, or sees none with it.
pub fn no_comment(number: i64) -> Response {
    see_other(comment_number_path(number))
}
