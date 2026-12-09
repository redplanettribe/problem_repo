//! Shared HTTP pieces every feature's handlers use: the Problem Details error, pagination and
//! client-IP resolution. Nothing here belongs to a single feature.

pub mod client_ip;
pub mod error;
pub mod pagination;
