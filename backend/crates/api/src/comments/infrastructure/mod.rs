//! The Postgres adapter: the repository **Comments** are kept in, and the read queries of a
//! **Post's** thread and of one **Comment** with the read models they fill.
//!
//! Nothing here imports from `http`, the feature's or the shared one.

mod comment_repository;
mod queries;
mod read_models;

pub use comment_repository::PgCommentRepository;
pub use queries::{count_before, count_thread, single_comment, thread_page};
pub use read_models::{
    CommentReadModel, SingleCommentReadModel, ThreadCommentReadModel, ThreadCountReadModel,
};
