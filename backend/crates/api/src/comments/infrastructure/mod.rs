//! The Postgres adapter of the repository **Comments** are kept in.
//!
//! Nothing here imports from `http`, the feature's or the shared one.

mod comment_repository;

pub use comment_repository::PgCommentRepository;
