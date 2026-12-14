//! The `seed-pictures` binary: puts the local stack's sample pictures into the store
//! `IMAGE_STORE` names and their rows into the database, after `backend/seeds/dev.sql` (spec
//! #281, "Locally"). `just seed` runs it; development only, so it is not a command of
//! `backend`, which is what production runs.

use std::time::Duration;

use anyhow::Context;
use api::{Config, JpegCleaner, LogFormat, StoreAdapter, init_logging, seed_pictures};
use sqlx::postgres::PgPoolOptions;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    init_logging(LogFormat::from_env()?).context("cannot install the logger")?;
    let config = Config::from_env()?;
    let store = StoreAdapter::from_config(&config.image_store)?;
    let pool = PgPoolOptions::new()
        .max_connections(1)
        .acquire_timeout(Duration::from_secs(10))
        .connect(&config.database_url)
        .await
        .context("cannot connect to the database")?;
    let seeded = seed_pictures(&pool, &store, &JpegCleaner::new()).await;
    pool.close().await;
    seeded.context("cannot seed the sample pictures")?;
    Ok(())
}
