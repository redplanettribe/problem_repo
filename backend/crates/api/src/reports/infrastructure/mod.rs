//! The Postgres adapter: where **Reports** are kept, and the read query the Operator's list of
//! them runs.
//!
//! Nothing here imports from `http`, the feature's or the shared one, and nothing here derives
//! `serde` or `utoipa` traits.

mod queries;
mod read_models;
mod report_repository;

pub use queries::received_since;
pub use read_models::ReportReadModel;
pub use report_repository::PgReportRepository;
