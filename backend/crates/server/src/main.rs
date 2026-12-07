//! The `backend` binary. `backend migrate` applies the embedded migrations (ADR 0007);
//! `backend serve` checks every embedded migration is applied, then runs the HTTP API.

use std::net::SocketAddr;
use std::process::ExitCode;
use std::time::Duration;

use anyhow::{Context, anyhow};
use api::{AppState, Config, LogFormat, MIGRATOR, check_schema, init_logging, router};
use sqlx::postgres::PgPoolOptions;
use tokio::net::TcpListener;

const USAGE: &str = "usage: backend <migrate|serve>";

/// The build's git SHA from the `GIT_SHA` build arg, or `dev` when it is unset.
const VERSION: &str = match option_env!("GIT_SHA") {
    Some(sha) if !sha.is_empty() => sha,
    _ => "dev",
};

#[tokio::main]
async fn main() -> anyhow::Result<ExitCode> {
    // JSON lines unless LOG_FORMAT=pretty, filtered by RUST_LOG (observability decision #29).
    init_logging(LogFormat::from_env()?).context("cannot install the logger")?;

    let command = std::env::args().nth(1);
    let result = match command.as_deref() {
        Some("migrate") => migrate().await,
        Some("serve") => serve().await,
        Some(other) => Err(anyhow!("unknown command `{other}`; {USAGE}")),
        None => Err(anyhow!("missing command; {USAGE}")),
    };
    // A failure is a log line like any other, so the platform's log viewer shows why the
    // process exited.
    Ok(match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            tracing::error!(error = format!("{error:#}"), "backend failed");
            ExitCode::FAILURE
        }
    })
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

    // Connect lazily: after startup, a database blip fails readiness, not the process.
    let pool = PgPoolOptions::new()
        .acquire_timeout(Duration::from_secs(3))
        .connect_lazy(&config.database_url)
        .context("invalid DATABASE_URL")?;

    // Never serve against a schema older than the binary (ADR 0007): exit before binding, so
    // the container never becomes ready and the previous release keeps serving.
    check_schema(&pool)
        .await
        .context("the database schema check failed")?;

    let listener = TcpListener::bind(config.bind_addr)
        .await
        .with_context(|| format!("cannot bind {}", config.bind_addr))?;
    tracing::info!(addr = %config.bind_addr, version = VERSION, "listening");

    axum::serve(
        listener,
        router(AppState {
            pool,
            version: VERSION,
            trusted_proxies: config.trusted_proxies,
        })
        // The TCP peer, which the request log reads the client's address from (ADR 0003).
        .into_make_service_with_connect_info::<SocketAddr>(),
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
