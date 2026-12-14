//! Shared HTTP pieces every feature's handlers use: the Problem Details error, pagination, the
//! client a request comes from, the CSRF check, the `303` a form is answered with and the
//! answer of a stored picture. Nothing here belongs to a single feature.

pub mod client;
pub mod csrf;
pub mod error;
pub mod pagination;
pub mod picture;
pub mod redirect;
