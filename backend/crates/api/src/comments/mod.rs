//! **Comments**: messages a **Member** writes under a **Problem** or a **Solution**, for anyone
//! to read (GLOSSARY.md). Everything about a **Post** takes its `PostKind`, so there is one way to
//! write a **Comment** and not one for each kind.
//!
//! Anyone reads a page of a **Post's** thread, and one **Comment** by its number: read queries
//! with their read models, and no use case.
//!
//! A maintainer hides one, shows it again and removes one with the `backend comment` commands of
//! `operator`, which also list the removals and apply them again around the restore of a database
//! backup; and `cleanup` is the feature's part of the hourly cleanup.
//!
//! Blocking a **Member** with `--hide-posts` hides all of theirs, in the transaction of the Members
//! feature, through what is re-exported here. So does what else reaches many at once: leaving the
//! site, in that feature too, after which they are posted by nobody, and removing a **Post**, in the
//! feature of its kind, which erases every one under it.
//!
//! Writing one is the adapter of the `domain` crate's `CommentRepository` port. No route calls
//! it yet: writing opens to **Members** once the **Privacy notice** they consent to covers
//! **Comments** (spec #480, "The two pull requests"), and so does the removal by its **Member**,
//! whose use case and adapter are here already. Until then `PgCommentRepository` is re-exported for
//! the tests that write and remove one.

mod cleanup;
mod http;
mod infrastructure;
mod operator;

pub use cleanup::clean_up;
// The addresses and the read of one are for a Report about a Comment, and two of the addresses for
// a login that returns to the form or to a Comment.
pub use http::{
    comment_form_path, comment_fragment, comment_number_path, comment_path, comment_routes,
    comment_seen_by, routes, solution_routes, thread_page_path,
};
pub use infrastructure::PgCommentRepository;
pub(crate) use infrastructure::{
    erase_comments_under, forget_who_commented, hide_comments_of, lock_member,
    lock_members_recorded_with, lock_posts_of,
};
pub use operator::{
    CommentCommandError, CommentRemovals, CommentToHide, CommentToRemove, CommentToUnhide,
    ReapplyCommentRemovalsError, UnreadableCommentCommand, UnreadableCommentRemovals,
    comment_removals_since, hide_comment_by_number, list_comment_removals,
    reapply_comment_removals, remove_comment_by_number, unhide_comment_by_number,
};
