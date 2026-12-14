//! Adapter pieces several features' adapters share: what calls another service and is no
//! feature's own.
//!
//! Like the shared `http`, nothing here imports from `http`, and nothing here derives `serde`
//! or `utoipa` traits.

pub mod sigv4;
