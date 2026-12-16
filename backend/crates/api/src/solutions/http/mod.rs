//! The HTTP adapter: the routes of proposing a **Solution** for a **Problem**, their request and
//! response DTOs, and where the browser is sent after each form.
//!
//! This layer hands a check to its use case with `infrastructure`'s adapters and calls its read
//! query; nothing flows the other way.

mod proposing_outcome;
mod requests;
mod responses;
mod routes;

pub use proposing_outcome::proposing_block_path;
pub use routes::routes;
