use domain::images::application::{CleanUpPicturesError, clean_up_pictures};
use sqlx::PgPool;
use time::OffsetDateTime;

use super::infrastructure::{PgImageRepository, StoreAdapter};
use crate::cleanup::CleanUpError;

/// Deletes, as of now, every object of `store` more than an hour old that no **Image** and no
/// **Avatar** points at, then the rows of the upload log older than a day, which no cap counts
/// any more (spec #281, "The cleanup and the commands"; ADR 0024). It is what makes "gone
/// within the hour" true for an object whose delete failed.
///
/// The hourly cleanup runs it (ADR 0011). Its log line says how many objects it deleted and
/// nothing of whose they were; a failure is logged at error, and the next run tries again.
///
/// # Errors
///
/// [`CleanUpError`] when the store or the database failed.
pub async fn clean_up(pool: &PgPool, store: &StoreAdapter) -> Result<(), CleanUpError> {
    let cleaned = clean_up_pictures(
        &PgImageRepository::new(pool),
        store,
        OffsetDateTime::now_utc(),
    )
    .await;
    match cleaned {
        Ok(deleted) => {
            tracing::info!(deleted, "the cleanup deleted the pictures no row points at");
            Ok(())
        }
        Err(error) => {
            let deleted = match error {
                CleanUpPicturesError::Store { deleted } => deleted,
                CleanUpPicturesError::Repository => 0,
            };
            tracing::error!(
                %error,
                deleted,
                "the cleanup could not delete the pictures no row points at"
            );
            Err(CleanUpError)
        }
    }
}
