//! Rules about text that belong to no feature in particular: the folding a **Username** and a
//! slug share (ADR 0013), the slug and the excerpt a post's reads carry (ADR 0018), and the
//! one-line reading a title, a **Place** and an excerpt share.

mod excerpt;
mod folding;
mod one_line;
mod slug;

pub use excerpt::excerpt;
pub(crate) use folding::{fold, fold_all};
pub(crate) use one_line::one_line;
pub use slug::slug;
