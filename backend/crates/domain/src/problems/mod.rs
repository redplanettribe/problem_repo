//! **Problems**: concrete needs someone in the community has (GLOSSARY.md).

pub mod application;
mod category_choice;
mod hiding;
mod posting_cap;
mod problem;
mod removal;
mod tag;

pub use category_choice::{CategoryChoice, CategoryError, MAX_CATEGORIES, OTHER_CATEGORY};
pub use hiding::Hiding;
pub use posting_cap::{
    CapReached, CapsInForce, FIRST_DAY, PostingCap, PostingCaps, StoredPosts, Wait,
};
pub use problem::{Problem, ProblemError, ProblemText};
pub use removal::{ListedRemoval, POSTER_KEPT_FOR, RecordedHide, RemovalRecord, Remover};
pub use tag::{MAX_TAGS, Tag, TagError, Tags};
