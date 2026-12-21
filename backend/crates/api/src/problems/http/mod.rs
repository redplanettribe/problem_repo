//! The HTTP adapter: the handlers, the request and response DTOs, a Problem's address on the
//! site, how the number of a post of either kind is written, and where the browser is sent after
//! posting a Problem, editing one, voting for one or removing one.
//!
//! This layer calls `infrastructure`'s read queries and maps their read models with `From`, and
//! hands a post, an edit, a **Vote** or a removal to its use case with `infrastructure`'s
//! adapters; nothing flows the other way. `responses` stays private to this module, so `infrastructure`
//! cannot name a DTO: the compiler keeps that direction. The one DTO re-exported is
//! `CategoryResponse`, which the list of **Solutions** names what narrowed it with.

mod address;
mod edit_outcome;
mod posting_outcome;
mod removal_outcome;
mod requests;
mod responses;
mod routes;
mod vote_outcome;

pub use address::{post_number, problem_number_path, problem_path};
pub use posting_outcome::{category_refusal_code, posting_cap_code, tag_cap_code, tag_refusal};
pub use requests::SearchParams;
pub use responses::{CategoryResponse, PostingStateResponse};
pub use routes::{public_page_routes, routes};
