//! The HTTP adapter: the routes a page of a **Post's** thread is read from, one per kind of
//! **Post**, the route one **Comment** is read from by its number, those a **Member** reads their own by,
//! the routes that write a **Comment**
//! under a **Post** of each kind and a **Reply**, that edit one, that remove one and that cast and
//! withdraw a **Vote** on one, where the browser goes after each, how a **Comment** looks on the
//! wire, and its addresses on the site.
//!
//! This layer calls `infrastructure`'s read queries and builds its responses from what they
//! fill, and hands what is written to its use case with `infrastructure`'s adapter; nothing flows the
//! other way.

mod address;
mod edit_outcome;
mod editing;
mod outcome_codes;
mod own_comments;
mod removal_outcome;
mod removing;
mod requests;
mod responses;
mod routes;
mod seen_comment;
mod vote_outcome;
mod voting;
mod writing;
mod writing_outcome;

pub use address::{
    comment_form_path, comment_fragment, comment_number_path, comment_path, thread_page_path,
};
pub use outcome_codes::{CommentCode, CommentNoticeCode};
pub use routes::{comment_routes, own_comment_routes, routes, solution_routes};
pub use seen_comment::comment_seen_by;
