//! The HTTP adapter: the routes a **Report** is sent to, one per kind of post and one
//! for a **Comment**, and where it sends
//! the browser next.
//!
//! This layer calls the `domain` crate's use case with `infrastructure`'s adapter; nothing
//! flows the other way.

mod outcome_codes;
mod report_outcome;
mod requests;
mod routes;

pub use routes::{comment_routes, routes, solution_routes};
