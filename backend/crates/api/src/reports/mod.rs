//! **Reports**: messages from anyone, **Member** or not, telling the **Operator** that a
//! **Problem** should not be on the site (GLOSSARY.md). It copies the shape of `members/` for
//! its write: a handler calls a use case of the `domain` crate with an adapter from
//! `infrastructure`.

mod cleanup;
mod http;
mod infrastructure;
mod operator;

pub use cleanup::clean_up;
pub use http::routes;
pub use operator::{ListReportsError, NotADate, list_reports, report_list_since};
