//! The `backend` binary. `backend migrate` applies the embedded migrations (ADR 0007);
//! `backend serve` checks every embedded migration is applied, then runs the HTTP API and,
//! every hour, the cleanup (ADR 0011). `backend member leave --username <name>` is the
//! Operator's command for a **Member** who asks by email to leave the site (ADR 0017).

use std::net::SocketAddr;
use std::process::ExitCode;
use std::time::Duration;

use anyhow::{Context, anyhow};
use api::{
    AppState, Config, LogFormat, MIGRATOR, SenderAdapter, check_schema, clean_up, init_logging,
    leave_by_username, router,
};
use sqlx::PgPool;
use sqlx::postgres::PgPoolOptions;
use tokio::net::TcpListener;

const USAGE: &str = "usage: backend <migrate|serve|member leave --username <name>>";

/// The build's git SHA from the `GIT_SHA` build arg, or `dev` when it is unset.
const VERSION: &str = match option_env!("GIT_SHA") {
    Some(sha) if !sha.is_empty() => sha,
    _ => "dev",
};

#[tokio::main]
async fn main() -> anyhow::Result<ExitCode> {
    // JSON lines unless LOG_FORMAT=pretty, filtered by RUST_LOG (observability decision #29).
    init_logging(LogFormat::from_env()?).context("cannot install the logger")?;

    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    let result = match arguments.as_slice() {
        ["migrate", ..] => migrate().await,
        ["serve", ..] => serve().await,
        ["member", "leave", "--username", username] => member_leave(username).await,
        ["member", ..] => Err(anyhow!("unknown `member` command; {USAGE}")),
        [other, ..] => Err(anyhow!("unknown command `{other}`; {USAGE}")),
        [] => Err(anyhow!("missing command; {USAGE}")),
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

/// Makes the **Member** known by `username` leave the site, then exits: the same erasure as
/// the "Sí, dejar el sitio" button, for a Member who cannot log in and asked by email.
///
/// The log line carries the id the Member had and never the name: the id is what the
/// Operator's log of the request keeps (ADR 0017).
async fn member_leave(username: &str) -> anyhow::Result<()> {
    let config = Config::from_env()?;
    let pool = PgPoolOptions::new()
        .max_connections(1)
        .acquire_timeout(Duration::from_secs(10))
        .connect(&config.database_url)
        .await
        .context("cannot connect to the database")?;
    // The erasure names every table that holds something of a Member, so it must not run
    // against a schema other than the one this binary was built for.
    check_schema(&pool)
        .await
        .context("the database schema check failed")?;
    let left = leave_by_username(&pool, username).await?;
    pool.close().await;
    let member_id = left.ok_or_else(|| anyhow!("no Member has that Username; nothing changed"))?;
    tracing::info!(%member_id, "the Member left the site");
    Ok(())
}

async fn serve() -> anyhow::Result<()> {
    let config = Config::from_env()?;
    let login_code_sender = SenderAdapter::from_config(&config.login_code_sender)?;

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

    // Not awaited: it runs for as long as the API serves, and ends with the process.
    tokio::spawn(clean_up_every_hour(pool.clone()));

    axum::serve(
        listener,
        router(AppState {
            pool,
            version: VERSION,
            public_origin: config.public_origin,
            login_code_sender,
        })
        // The TCP peer, which the client is resolved from (ADR 0015).
        .into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(shutdown_signal())
    .await
    .context("server error")
}

/// How often the cleanup runs.
const CLEANUP_INTERVAL: Duration = Duration::from_secs(60 * 60);

/// Runs the cleanup at start and then every hour, for as long as the API serves.
///
/// A run that fails is logged and the next one tries again: nothing depends on it, because
/// lookups ignore what it would have deleted.
async fn clean_up_every_hour(pool: PgPool) {
    let mut interval = tokio::time::interval(CLEANUP_INTERVAL);
    // After a stall, run once and wait the full hour, rather than catching up in a burst.
    interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    loop {
        interval.tick().await;
        if let Err(error) = clean_up(&pool).await {
            tracing::warn!(%error, "the hourly cleanup failed; it runs again in an hour");
        }
    }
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
