use std::env;
use std::net::SocketAddr;

use crate::http::csrf::{InvalidPublicOrigin, PublicOrigin};

/// Configuration read from the environment at startup.
#[derive(Debug, Clone)]
pub struct Config {
    pub database_url: String,
    /// Where the API listens; `127.0.0.1:8081` behind Next.js in the production container.
    pub bind_addr: SocketAddr,
    /// The origin the site is served from, which the CSRF check compares `Origin` with
    /// (ADR 0011). It has no default: a wrong guess would refuse every write, or accept a
    /// forged one.
    pub public_origin: PublicOrigin,
}

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("{0} must be set")]
    Missing(&'static str),
    #[error("{name} is not a valid socket address: {value}")]
    InvalidAddr { name: &'static str, value: String },
    #[error("{name} is {reason}")]
    InvalidOrigin {
        name: &'static str,
        /// Not the error's `source`, which the log would print a second time after the message.
        reason: InvalidPublicOrigin,
    },
}

const DEFAULT_BIND_ADDR: &str = "127.0.0.1:8081";

impl Config {
    pub fn from_env() -> Result<Self, ConfigError> {
        Ok(Self {
            database_url: env::var("DATABASE_URL")
                .map_err(|_| ConfigError::Missing("DATABASE_URL"))?,
            bind_addr: parse_addr("API_BIND_ADDR", DEFAULT_BIND_ADDR)?,
            public_origin: parse_origin("PUBLIC_ORIGIN")?,
        })
    }
}

fn parse_addr(name: &'static str, default: &str) -> Result<SocketAddr, ConfigError> {
    let value = env::var(name).unwrap_or_else(|_| default.to_owned());
    value
        .parse()
        .map_err(|_| ConfigError::InvalidAddr { name, value })
}

fn parse_origin(name: &'static str) -> Result<PublicOrigin, ConfigError> {
    env::var(name)
        .map_err(|_| ConfigError::Missing(name))?
        .parse()
        .map_err(|reason| ConfigError::InvalidOrigin { name, reason })
}
