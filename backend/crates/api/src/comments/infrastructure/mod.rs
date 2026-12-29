//! The Postgres adapter: the repository **Comments** are kept in, and the read queries of a
//! **Post's** thread and of one **Comment** with the read models they fill. `erasure` is the
//! lock on a **Comment** and its **Replies** and what a removal does to the rows, within the
//! transaction of whoever takes it, and `by_member` hides all those of one **Member** within the
//! transaction that blocks them.
//!
//! Nothing here imports from `http`, the feature's or the shared one.

mod by_member;
mod comment_repository;
mod erasure;
mod queries;
mod read_models;

pub use by_member::{hide_comments_of, lock_posts_of};
pub use comment_repository::{PgCommentRepository, lock_member};
pub use erasure::removed;
pub use queries::{count_before, count_thread, single_comment, thread_page};
pub use read_models::{
    CommentReadModel, HeldInPlace, SingleCommentReadModel, ThreadCountReadModel,
    ThreadPlaceReadModel,
};
