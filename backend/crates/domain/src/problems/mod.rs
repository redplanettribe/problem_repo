//! **Problems**: concrete needs someone in the community has (GLOSSARY.md).
//!
//! What every kind of post shares lives here too, and other features take it from this surface:
//! [`PostKind`], [`PostId`], the posting caps, [`REPEAT_WINDOW`], [`Hiding`], with hiding a post
//! and showing it again, in [`application`], [`Remover`] and [`RemovalRecord`], with forgetting
//! who posted a **Removed** one, in [`application`] too; and how a post is filed, [`CategoryChoice`], [`Tags`], [`TagRulings`] and [`NewTagCap`], one set of rules for a
//! **Problem** and a **Solution** (ADR 0027).

pub mod application;
mod category_choice;
mod hiding;
mod new_tag_cap;
mod post_kind;
mod posting_cap;
mod problem;
mod removal;
mod repeat_window;
mod tag;
mod tag_rulings;

pub use category_choice::{CategoryChoice, CategoryError, MAX_CATEGORIES, OTHER_CATEGORY};
pub use hiding::Hiding;
pub use new_tag_cap::{NEW_TAGS_PER_DAY, NewTagCap, TAG_CREATIONS_KEPT_FOR, TagCapReached};
pub use post_kind::{PostId, PostKind, PostNumber};
pub use posting_cap::{
    CapReached, CapsInForce, FIRST_DAY, PostingCap, PostingCaps, StoredPosts, Wait,
};
pub use problem::{Problem, ProblemError, ProblemText};
pub(crate) use removal::poster_while_counted;
pub use removal::{ListedRemoval, POSTER_KEPT_FOR, RecordedHide, RemovalRecord, Remover};
pub use repeat_window::REPEAT_WINDOW;
pub use tag::{MAX_TAGS, Tag, TagError, Tags};
pub use tag_rulings::TagRulings;
