//! The HTTP adapter: the routes of proposing a **Solution** for a **Problem** and of reading
//! **Solutions**, their request and response DTOs, and where the browser is sent after each form.
//!
//! This layer hands a check and a post to their use cases with `infrastructure`'s adapters and
//! calls its read queries; nothing flows the other way.

mod proposing_outcome;
mod requests;
mod responses;
mod routes;

pub use proposing_outcome::proposing_block_path;
pub use routes::{routes, solution_routes};
