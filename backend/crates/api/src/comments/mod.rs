//! **Comments**: messages a **Member** writes under a **Problem** or a **Solution**, for anyone
//! to read (GLOSSARY.md). Everything about a **Post** takes its `PostKind`, so there is one way to
//! write a **Comment** and not one for each kind.
//!
//! Anyone reads a page of a **Post's** thread, and one **Comment** by its number: read queries
//! with their read models, and no use case.
//!
//! Writing one is the adapter of the `domain` crate's `CommentRepository` port. No route calls
//! it yet: writing opens to **Members** once the **Privacy notice** they consent to covers
//! **Comments** (spec #480, "The two pull requests"). Until then `PgCommentRepository` is
//! re-exported for the tests that write one.

mod http;
mod infrastructure;

pub use http::{comment_routes, routes, solution_routes};
pub use infrastructure::PgCommentRepository;
