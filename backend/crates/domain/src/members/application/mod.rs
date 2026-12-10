//! The use cases of the Members feature and the ports they need.
//!
//! A use case is a function generic over its ports that is handed the current time, so it
//! knows nothing of cookies, HTTP or the clock.

mod authenticate;
mod delete_ended_sessions;
#[cfg(test)]
mod fakes;
mod log_out;
mod ports;
mod start_session;

pub use authenticate::authenticate;
pub use delete_ended_sessions::delete_ended_sessions;
pub use log_out::log_out;
pub use ports::{RepositoryError, SessionRepository};
pub use start_session::start_session;
