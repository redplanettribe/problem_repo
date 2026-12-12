//! **Problems**: concrete needs someone in the community has (GLOSSARY.md). Read-only for now.
//!
//! The reference shape for a feature: `infrastructure` talks to Postgres and `http` talks HTTP.
//! Each owns its representation, and the only place they meet is a `From` in `http`. Reads skip
//! the domain on purpose: listing protects no invariant, so no use case or entity sits here.
//!
//! What it re-exports beside its routes is for a feature that hangs from a **Problem**, as a
//! **Report** does: how a request names one, the read that finds it among those anyone may
//! see, and its address on the site.

mod http;
mod infrastructure;

pub use http::{problem_number, problem_number_path, problem_path, routes};
pub use infrastructure::by_number;
