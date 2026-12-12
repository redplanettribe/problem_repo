//! The HTTP adapter: the handlers, the request and response DTOs, a Problem's address on the
//! site, and where the browser is sent after posting one.
//!
//! This layer calls `infrastructure`'s read queries and maps their read models with `From`, and
//! hands a post to the use case with `infrastructure`'s adapter; nothing flows the other way.
//! `responses` stays private to this module, so `infrastructure` cannot name a DTO: the
//! compiler keeps that direction.

mod address;
mod posting_outcome;
mod requests;
mod responses;
mod routes;

pub use address::{problem_number, problem_number_path, problem_path};
pub use routes::routes;
