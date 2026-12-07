//! The HTTP API: feature modules, the router and shared infrastructure.

mod app;
mod config;
mod health;

pub use app::{AppState, router};
pub use config::{Config, ConfigError};
