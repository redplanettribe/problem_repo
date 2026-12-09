//! **Problems**: concrete needs someone in the community has (GLOSSARY.md). Read-only for now.
//!
//! The reference shape for a feature: `infrastructure` talks to Postgres and `http` talks HTTP.
//! Each owns its representation, and the only place they meet is a `From` in `http`. Reads skip
//! the domain on purpose: listing protects no invariant, so no use case or entity sits here.

mod http;
mod infrastructure;

pub use http::routes;
