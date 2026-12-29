//! **Comments**: messages a **Member** writes under a **Problem** or a **Solution**, for anyone
//! to read (GLOSSARY.md). Everything about a **Post** takes its `PostKind`, so there is one way to
//! write a **Comment** and not one for each kind.
//!
//! Anyone reads a page of a **Post's** thread, and one **Comment** by its number: read queries
//! with their read models, and no use case but the one that says whether a **Member** may write.
//!
//! A maintainer hides one, shows it again and removes one with the `backend comment` commands of
//! `operator`, which also list the removals and apply them again around the restore of a database
//! backup; and `cleanup` is the feature's part of the hourly cleanup.
//!
//! Blocking a **Member** with `--hide-posts` hides all of theirs, in the transaction of the Members
//! feature, through what is re-exported here. So does what else reaches many at once: leaving the
//! site, in that feature too, after which they are posted by nobody, and removing a **Post**, in the
//! feature of its kind, which erases every one under it. The features of both kinds also take from here
//! how many **Comments** each **Post** of a list has, for its card.
//!
//! A **Member** writes one from a form of the thread, and edits theirs from a page of its own, each
//! through its use case of the `domain` crate and the adapter of its `CommentRepository` port. Removing their own has its use case and that adapter,
//! and no route yet (spec #480), so `PgCommentRepository` is re-exported for the tests that remove
//! one, and for those that arrange one.

mod cleanup;
mod http;
mod infrastructure;
mod operator;

pub use cleanup::clean_up;
// The addresses and the read of one are for a Report about a Comment, and two of the addresses for
// a login that returns to the form or to a Comment. The outcome codes are for the sets of the pages
// of a Problem and of a Solution, which nest them.
pub use http::{
    CommentCode, CommentNoticeCode, comment_form_path, comment_fragment, comment_number_path,
    comment_path, comment_routes, comment_seen_by, routes, solution_routes, thread_page_path,
};
pub use infrastructure::PgCommentRepository;
pub(crate) use infrastructure::{
    count_of_each_post, erase_comments_under, forget_who_commented, hide_comments_of, lock_member,
    lock_members_recorded_with, lock_posts_of,
};
pub use operator::{
    CommentCommandError, CommentRemovals, CommentToHide, CommentToRemove, CommentToUnhide,
    ReapplyCommentRemovalsError, UnreadableCommentCommand, UnreadableCommentRemovals,
    comment_removals_since, hide_comment_by_number, list_comment_removals,
    reapply_comment_removals, remove_comment_by_number, unhide_comment_by_number,
};
