//! The Postgres adapter: the session repository, the session token, the write that stores a
//! **Member**, and the read queries.
//!
//! Nothing here imports from `http`, the feature's or the shared one, and nothing here derives
//! `serde` or `utoipa` traits.

mod member_store;
mod queries;
mod session_repository;
mod session_token;

pub use member_store::insert_member;
pub use queries::login_email;
pub use session_repository::PgSessionRepository;
pub use session_token::{NoRandomness, SessionToken};

/// The issuer of a **Login** that is an email address (ADR 0012); its subject is the address.
const EMAIL_ISSUER: &str = "email";
