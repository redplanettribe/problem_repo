//! **Reports**: messages from anyone, **Member** or not, telling the **Operator** that a
//! **Problem** should not be on the site (GLOSSARY.md). It copies the shape of `members/` for
//! its write: a handler calls a use case of the `domain` crate with an adapter from
//! `infrastructure`.

mod http;
mod infrastructure;

pub use http::routes;
