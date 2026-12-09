//! Process wiring: configuration, the migrator and the schema check, and telemetry.
//!
//! The database pool is not built here: the `server` crate builds it and hands it to `AppState`.

pub mod config;
pub mod db;
pub mod telemetry;
