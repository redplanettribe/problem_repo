//! Rules about text that belong to no feature in particular: the folding a **Username** and a
//! slug share (ADR 0013, ADR 0018).

mod folding;

pub(crate) use folding::{fold, fold_all};
