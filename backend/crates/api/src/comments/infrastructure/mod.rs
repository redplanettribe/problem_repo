//! The Postgres adapters: the repository **Comments** are kept in, that of the **Votes** on them, and the read queries of a
//! **Post's** thread, of one **Comment** and of those one **Member** wrote, with the read models they
//! fill. `erasure` is the
//! lock on a **Comment** and its **Replies** and what a removal does to the rows, within the
//! transaction of whoever takes it, that of a whole **Post** and that of a **Member** who leaves and
//! asks for it included, and `by_member` hides all
//! those of one **Member** within the transaction that blocks them, leaves them posted by nobody
//! within the one in which they leave, and deletes the **Votes** they cast.
//!
//! Nothing here imports from `http`, the feature's or the shared one.

mod by_member;
mod comment_repository;
mod erasure;
mod queries;
mod read_models;
mod vote_repository;

pub use by_member::{delete_votes_cast_by, forget_who_commented, hide_comments_of, lock_posts_of};
pub use comment_repository::{PgCommentRepository, lock_member};
pub use erasure::{
    erase_comments_of, erase_comments_under, lock_members_recorded_with, removals_since, removed,
};
pub use queries::{
    count_before, count_of_each_post, count_posted_by_member, count_thread, own_comment,
    posted_by_member, single_comment, stored_votes_on_own, thread_page,
};
pub use read_models::{
    CommentReadModel, HeldInPlace, OwnCommentReadModel, SingleCommentReadModel,
    ThreadCountReadModel, ThreadPlaceReadModel, pages_of,
};
pub use vote_repository::PgCommentVoteRepository;
