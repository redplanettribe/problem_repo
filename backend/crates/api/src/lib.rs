//! The HTTP API: feature modules, the router and shared infrastructure.

mod app;
mod config;
mod db;
mod error;
mod health;
mod pagination;
mod problems;

pub use app::{AppState, openapi, openapi_json, router};
pub use config::{Config, ConfigError};
pub use db::MIGRATOR;
