//! The HTTP adapter: the handlers, the request and response DTOs, a Problem's address on the
//! site, and where the browser is sent after posting one, editing one, voting for one or
//! removing one.
//!
//! This layer calls `infrastructure`'s read queries and maps their read models with `From`, and
//! hands a post, an edit, a **Vote** or a removal to its use case with `infrastructure`'s
//! adapters; nothing flows the other way. `responses` stays private to this module, so `infrastructure`
//! cannot name a DTO: the compiler keeps that direction.

mod address;
mod edit_outcome;
mod posting_outcome;
mod removal_outcome;
mod requests;
mod responses;
mod routes;
mod vote_outcome;

pub use address::{problem_number, problem_number_path, problem_path};
pub use posting_outcome::posting_cap_code;
pub use routes::{public_page_routes, routes};
