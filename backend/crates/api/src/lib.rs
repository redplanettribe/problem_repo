//! The HTTP API: feature modules, the router, the shared HTTP pieces and the process wiring.
//!
//! Feature modules (`health`, `members`, `problems`) hold only their feature. Shared HTTP plumbing lives in
//! `http`, process wiring in `platform`, and `app` is the single composition root: it defines
//! `AppState` and builds the router.

mod app;
mod health;
mod http;
mod members;
mod platform;
mod problems;

pub use app::{AppState, openapi, openapi_json, router};
pub use http::csrf::{InvalidPublicOrigin, PublicOrigin};
// The cleanup is for `server`; the rest is what a test needs to log a Member in without walking
// through the login flow.
pub use members::{
    CONSENT_VERSION, CleanUpError, NoRandomness, PgSessionRepository, SESSION_COOKIE, SessionToken,
    clean_up, insert_member, session_cookie,
};
pub use platform::config::{Config, ConfigError};
pub use platform::db::{MIGRATOR, SchemaError, check_schema};
pub use platform::telemetry::{
    InvalidLogFormat, LogFormat, REQUEST_ID_HEADER, init_logging, subscriber,
};
