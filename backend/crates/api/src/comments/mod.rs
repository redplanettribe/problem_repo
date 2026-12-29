//! **Comments**: messages a **Member** writes under a **Problem** or a **Solution**, for anyone
//! to read (GLOSSARY.md). Everything about a **Post** takes its `PostKind`, so there is one way to
//! write a **Comment** and not one for each kind.
//!
//! Anyone reads a page of a **Post's** thread, and one **Comment** by its number: read queries
//! with their read models, and no use case.
//!
//! A maintainer hides one, shows it again and removes one with the `backend comment` commands of
//! `operator`.
//!
//! Writing one is the adapter of the `domain` crate's `CommentRepository` port. No route calls
//! it yet: writing opens to **Members** once the **Privacy notice** they consent to covers
//! **Comments** (spec #480, "The two pull requests"), and so does the removal by its **Member**,
//! whose use case and adapter are here already. Until then `PgCommentRepository` is re-exported for
//! the tests that write and remove one.

mod http;
mod infrastructure;
mod operator;

pub use http::{comment_routes, routes, solution_routes};
pub use infrastructure::PgCommentRepository;
pub use operator::{
    CommentCommandError, CommentToHide, CommentToRemove, CommentToUnhide, UnreadableCommentCommand,
    hide_comment_by_number, remove_comment_by_number, unhide_comment_by_number,
};
