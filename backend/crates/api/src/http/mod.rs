//! Shared HTTP pieces every feature's handlers use: the Problem Details error, pagination, the
//! client a request comes from and the CSRF check. Nothing here belongs to a single feature.

pub mod client;
pub mod csrf;
pub mod error;
pub mod pagination;
