use std::env;
use std::net::SocketAddr;

use crate::http::client_ip::{InvalidTrustedProxy, TrustedProxies};

/// Configuration read from the environment at startup.
#[derive(Debug, Clone)]
pub struct Config {
    pub database_url: String,
    /// Where the API listens; `127.0.0.1:8081` behind Next.js in the production container.
    pub bind_addr: SocketAddr,
    /// Proxies whose `X-Forwarded-For` is believed, from `TRUSTED_PROXIES`; loopback when unset.
    pub trusted_proxies: TrustedProxies,
}

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("{0} must be set")]
    Missing(&'static str),
    #[error("{name} is not a valid socket address: {value}")]
    InvalidAddr { name: &'static str, value: String },
    #[error("TRUSTED_PROXIES is invalid")]
    InvalidTrustedProxies(#[from] InvalidTrustedProxy),
}

const DEFAULT_BIND_ADDR: &str = "127.0.0.1:8081";

impl Config {
    pub fn from_env() -> Result<Self, ConfigError> {
        Ok(Self {
            database_url: env::var("DATABASE_URL")
                .map_err(|_| ConfigError::Missing("DATABASE_URL"))?,
            bind_addr: parse_addr("API_BIND_ADDR", DEFAULT_BIND_ADDR)?,
            trusted_proxies: match env::var("TRUSTED_PROXIES") {
                Ok(value) => value.parse()?,
                Err(_) => TrustedProxies::default(),
            },
        })
    }
}

fn parse_addr(name: &'static str, default: &str) -> Result<SocketAddr, ConfigError> {
    let value = env::var(name).unwrap_or_else(|_| default.to_owned());
    value
        .parse()
        .map_err(|_| ConfigError::InvalidAddr { name, value })
}
