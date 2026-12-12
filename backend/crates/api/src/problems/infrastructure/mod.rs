//! The Postgres adapter: the read queries and the read models they fill.
//!
//! Nothing here imports from `http`, the feature's or the shared one, and nothing here derives
//! `serde` or `utoipa` traits: how a Problem looks on the wire is `http`'s business.

mod queries;
mod read_models;

pub use queries::{by_number, count, list, sitemap};
pub use read_models::{ProblemReadModel, ProblemSitemapEntryReadModel};
