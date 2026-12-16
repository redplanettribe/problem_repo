//! The adapters: those of the port a **Repository's** host is asked through, and the Postgres
//! one, which keeps the checks of **Repositories** and reads them back.
//!
//! Nothing here imports from `http`, the feature's or the shared one, and nothing here derives
//! `serde` or `utoipa` traits.

mod allowance;
mod check_repository;
mod host_api;
mod hosts;
mod live_hosts;
mod queries;
mod read_models;
mod sample_hosts;

pub use check_repository::PgRepositoryCheckRepository;
pub use hosts::HostsAdapter;
pub use queries::usable_check;
pub use read_models::CheckedRepositoryReadModel;
