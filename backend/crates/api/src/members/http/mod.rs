//! The HTTP adapter: the routes, the session cookie and the extractor that tells a handler who
//! the current **Member** is.
//!
//! This layer calls the `domain` crate's use cases with `infrastructure`'s adapters; nothing
//! flows the other way. `responses` stays private, so `infrastructure` cannot name a DTO.

mod current_member;
mod errors;
mod responses;
mod routes;
mod session_cookie;

pub use current_member::CurrentMember;
pub use routes::routes;
pub use session_cookie::{SESSION_COOKIE, session_cookie};
