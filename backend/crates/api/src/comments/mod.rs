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
//! site, in that feature too, after which they are posted by nobody, or **Removed** when their
//! **Member** asked for it, and removing a **Post**, in the
//! feature of its kind, which erases every one under it. The features of both kinds also take from here
//! how many **Comments** each **Post** of a list has, for its card.
//!
//! A **Member** writes one from a form of the thread, and edits and removes theirs from pages of their
//! own, each through its use case of the `domain` crate and the adapter of its `CommentRepository` port,
//! `PgCommentRepository`, which is re-exported for the tests that arrange one. They find all of theirs on
//! a private list, read by queries too, whose count the Members feature takes for the read of the
//! **Member** who is logged in.
//!
//! A **Member** casts a **Vote** on one and withdraws it from the two forms of its pill, through two use
//! cases more, over `PgCommentVoteRepository`, which is re-exported for those tests too. All those a
//! **Member** cast go when they leave, and when a maintainer removes the **Votes** of a **Blocked**
//! one, each in the transaction of the feature that owns it, through what is re-exported here.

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
    comment_path, comment_routes, comment_seen_by, own_comment_routes, routes, solution_routes,
    thread_page_path,
};
pub use infrastructure::{PgCommentRepository, PgCommentVoteRepository};
pub(crate) use infrastructure::{
    count_of_each_post, count_posted_by_member, delete_votes_cast_by, erase_comments_of,
    erase_comments_under, forget_who_commented, hide_comments_of, lock_member,
    lock_members_recorded_with, lock_posts_of,
};
pub use operator::{
    CommentCommandError, CommentRemovals, CommentToHide, CommentToRemove, CommentToUnhide,
    ReapplyCommentRemovalsError, UnreadableCommentCommand, UnreadableCommentRemovals,
    comment_removals_since, hide_comment_by_number, list_comment_removals,
    reapply_comment_removals, remove_comment_by_number, unhide_comment_by_number,
};
