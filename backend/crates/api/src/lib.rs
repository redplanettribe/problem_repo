//! The HTTP API: feature modules, the router and shared infrastructure.

mod app;
mod client_ip;
mod config;
mod db;
mod error;
mod health;
mod pagination;
mod problems;
mod telemetry;

pub use app::{AppState, openapi, openapi_json, router};
pub use client_ip::{InvalidTrustedProxy, TrustedProxies};
pub use config::{Config, ConfigError};
pub use db::{MIGRATOR, SchemaError, check_schema};
pub use telemetry::{InvalidLogFormat, LogFormat, REQUEST_ID_HEADER, init_logging, subscriber};
