//! **Problems**: concrete needs someone in the community has (GLOSSARY.md).

pub mod application;
mod hiding;
mod posting_cap;
mod problem;
mod removal;

pub use hiding::Hiding;
pub use posting_cap::{
    CapReached, CapsInForce, FIRST_DAY, PostingCap, PostingCaps, StoredPosts, Wait,
};
pub use problem::{Problem, ProblemError, ProblemText};
pub use removal::{ListedRemoval, POSTER_KEPT_FOR, RecordedHide, RemovalRecord, Remover};
