//! The inner layers of the backend: `domain` (entities, value objects and their invariants)
//! and, later, `application` (use cases and the port traits they need), sliced by feature.
//!
//! Dependencies point inward, so this crate knows nothing of HTTP, SQL or JSON: it depends
//! only on `uuid`, `time` and `thiserror`, and `deny.toml` bans the framework crates, and the
//! decoder of pictures, from it.

pub mod comments;
pub mod images;
pub mod members;
pub mod problems;
pub mod reports;
pub mod solutions;
pub mod text;
