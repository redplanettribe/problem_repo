//! **Members**: people in the community who have logged in and picked a **Username**
//! (GLOSSARY.md). The first write feature, so it follows the write path in `ARCHITECTURE.md`:
//! a handler calls a use case of the `domain` crate with an adapter from `infrastructure`.
//!
//! What it re-exports is its surface. Another feature asks a handler for [`CurrentMember`] and
//! never reads a cookie or a session itself.

mod cleanup;
mod consent;
mod http;
mod infrastructure;

pub use cleanup::{CleanUpError, clean_up};
pub use consent::CONSENT_VERSION;
pub use http::{CurrentMember, SESSION_COOKIE, routes, session_cookie};
pub use infrastructure::{NoRandomness, PgSessionRepository, SessionToken, insert_member};
