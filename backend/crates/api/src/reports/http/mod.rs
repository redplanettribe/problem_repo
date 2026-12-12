//! The HTTP adapter: the route a **Report** is sent to and where it sends the browser next.
//!
//! This layer calls the `domain` crate's use case with `infrastructure`'s adapter; nothing
//! flows the other way.

mod report_outcome;
mod requests;
mod routes;

pub use routes::routes;
