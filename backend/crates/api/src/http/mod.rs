//! Shared HTTP pieces every feature's handlers use: the Problem Details error, pagination and
//! the client a request comes from. Nothing here belongs to a single feature.

pub mod client;
pub mod error;
pub mod pagination;
