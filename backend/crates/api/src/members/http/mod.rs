//! The HTTP adapter: the routes, the two cookies and the extractor that tells a handler who
//! the current **Member** is.
//!
//! This layer calls the `domain` crate's use cases with `infrastructure`'s adapters; nothing
//! flows the other way. `responses` stays private, so `infrastructure` cannot name a DTO.

mod avatar_outcome;
mod cookies;
mod current_member;
mod errors;
mod login_cookie;
mod login_outcome;
mod outcome_codes;
mod public_page;
mod requests;
mod responses;
mod routes;
mod session_cookie;

pub use current_member::CurrentMember;
pub use login_cookie::{LOGIN_COOKIE, login_cookie};
pub use public_page::public_page_member;
pub use routes::{avatar_serving_routes, routes};
pub use session_cookie::{SESSION_COOKIE, session_cookie};
