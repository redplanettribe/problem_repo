//! Rules about text that belong to no feature in particular: the folding a **Username** and a
//! slug share (ADR 0013), and the slug and the excerpt a post's reads carry (ADR 0018).
//! **Problems** use them first; **Solutions** reuse them.

mod excerpt;
mod folding;
mod slug;

pub use excerpt::excerpt;
pub(crate) use folding::{fold, fold_all};
pub use slug::slug;
