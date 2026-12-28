//! The Postgres adapter: the repository **Comments** are kept in, and the read queries of a
//! **Post's** thread with the read models they fill.
//!
//! Nothing here imports from `http`, the feature's or the shared one.

mod comment_repository;
mod queries;
mod read_models;

pub use comment_repository::PgCommentRepository;
pub use queries::{count_thread, thread_page};
pub use read_models::{CommentReadModel, ThreadCommentReadModel, ThreadCountReadModel};
