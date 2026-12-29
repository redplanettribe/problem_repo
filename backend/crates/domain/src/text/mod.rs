//! Rules about text that belong to no feature in particular: the folding a **Username** and a
//! slug share (ADR 0013), the slug and the excerpt a post's reads carry (ADR 0018), and the
//! one-line reading a title, a **Solution's** name, a **Place** and an excerpt share, the
//! paragraphs a description and the text of a **Comment** are read as, and the cleaning of the
//! words a person searches.
//!
//! `fold_all` is public so that the `api` crate's tests can hold the database's `search_fold`
//! to the same rule (spec #268).

mod excerpt;
mod folding;
mod one_line;
mod paragraphs;
mod searched_words;
mod slug;

pub use excerpt::excerpt;
pub(crate) use folding::fold;
pub use folding::fold_all;
pub(crate) use one_line::one_line;
pub(crate) use paragraphs::paragraphs;
pub use searched_words::{SEARCHED_WORDS_MAX, searched_words};
pub use slug::slug;
