//! The `backend` binary. `backend migrate` applies the embedded migrations (ADR 0007);
//! `backend serve` runs the HTTP API.

use std::time::Duration;

use anyhow::{Context, bail};
use api::{AppState, Config, LogFormat, MIGRATOR, init_logging, router};
use sqlx::postgres::PgPoolOptions;
use tokio::net::TcpListener;

const USAGE: &str = "usage: backend <migrate|serve>";

/// The build's git SHA from the `GIT_SHA` build arg, or `dev` when it is unset.
const VERSION: &str = match option_env!("GIT_SHA") {
    Some(sha) if !sha.is_empty() => sha,
    _ => "dev",
};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // JSON lines unless LOG_FORMAT=pretty, filtered by RUST_LOG (observability decision #29).
    init_logging(LogFormat::from_env()?).context("cannot install the logger")?;

    let command = std::env::args().nth(1);
    match command.as_deref() {
        Some("migrate") => migrate().await,
        Some("serve") => serve().await,
        Some(other) => bail!("unknown command `{other}`; {USAGE}"),
        None => bail!("missing command; {USAGE}"),
    }
}

/// Applies every embedded migration not yet applied, each in its own transaction, then exits.
/// The same command runs on every backend restart in dev and as the production pre-deploy job.
async fn migrate() -> anyhow::Result<()> {
    let config = Config::from_env()?;
    let pool = PgPoolOptions::new()
        .max_connections(1)
        .acquire_timeout(Duration::from_secs(10))
        .connect(&config.database_url)
        .await
        .context("cannot connect to the database")?;
    MIGRATOR.run(&pool).await.context("migration failed")?;
    tracing::info!(
        embedded = MIGRATOR.iter().count(),
        "database schema is up to date"
    );
    pool.close().await;
    Ok(())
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
