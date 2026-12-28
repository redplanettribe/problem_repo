//! The HTTP adapter: the routes a page of a **Post's** thread is read from, one per kind of
//! **Post**, the route one **Comment** is read from by its number, and how a **Comment** looks on
//! the wire.
//!
//! This layer calls `infrastructure`'s read queries and builds its responses from what they
//! fill; nothing flows the other way.

mod requests;
mod responses;
mod routes;

pub use routes::{comment_routes, routes, solution_routes};
