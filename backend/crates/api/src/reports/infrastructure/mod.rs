//! The Postgres adapter: where **Reports** are kept.
//!
//! Nothing here imports from `http`, the feature's or the shared one, and nothing here derives
//! `serde` or `utoipa` traits.

mod report_repository;

pub use report_repository::PgReportRepository;
