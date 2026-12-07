//! The `backend` binary. `backend serve` runs the HTTP API.

use std::time::Duration;

use anyhow::{Context, bail};
use api::{AppState, Config, router};
use sqlx::postgres::PgPoolOptions;
use tokio::net::TcpListener;
use tracing_subscriber::EnvFilter;

/// The build's git SHA from the `GIT_SHA` build arg, or `dev` when it is unset.
const USAGE: &str = "usage: backend serve";

const VERSION: &str = match option_env!("GIT_SHA") {
    Some(sha) if !sha.is_empty() => sha,
    _ => "dev",
};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()))
        .init();

    let command = std::env::args().nth(1);
    match command.as_deref() {
        Some("serve") => serve().await,
        Some(other) => bail!("unknown command `{other}`; {USAGE}"),
        None => bail!("missing command; {USAGE}"),
    }
}

async fn serve() -> anyhow::Result<()> {
    let config = Config::from_env()?;

    // Connect lazily so the process starts and answers liveness while the database is down;
    // readiness reports the database separately.
    let pool = PgPoolOptions::new()
        .acquire_timeout(Duration::from_secs(3))
        .connect_lazy(&config.database_url)
        .context("invalid DATABASE_URL")?;

    let listener = TcpListener::bind(config.bind_addr)
        .await
        .with_context(|| format!("cannot bind {}", config.bind_addr))?;
    tracing::info!(addr = %config.bind_addr, version = VERSION, "listening");

    axum::serve(
        listener,
        router(AppState {
            pool,
            version: VERSION,
        }),
    )
    .with_graceful_shutdown(shutdown_signal())
    .await
    .context("server error")
}

async fn shutdown_signal() {
    let ctrl_c = async {
        if let Err(error) = tokio::signal::ctrl_c().await {
            tracing::error!(%error, "cannot listen for Ctrl-C");
        }
    };
    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut signal) => {
                signal.recv().await;
            }
            Err(error) => tracing::error!(%error, "cannot listen for SIGTERM"),
        }
    };
    tokio::select! {
        () = ctrl_c => {},
        () = terminate => {},
    }
    tracing::info!("shutting down");
}
