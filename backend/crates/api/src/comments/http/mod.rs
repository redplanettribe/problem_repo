//! The HTTP adapter: the routes a page of a **Post's** thread is read from, one per kind of
//! **Post**, the route one **Comment** is read from by its number, how a **Comment** looks on the
//! wire, and its addresses on the site.
//!
//! This layer calls `infrastructure`'s read queries and builds its responses from what they
//! fill; nothing flows the other way.

mod address;
mod requests;
mod responses;
mod routes;
mod seen_comment;

pub use address::{
    comment_form_path, comment_fragment, comment_number_path, comment_path, thread_page_path,
};
pub use routes::{comment_routes, routes, solution_routes};
pub use seen_comment::comment_seen_by;
