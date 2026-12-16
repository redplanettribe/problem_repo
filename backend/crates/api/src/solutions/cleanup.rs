use domain::solutions::application::forget_old_checks;
use sqlx::PgPool;
use time::OffsetDateTime;

use super::infrastructure::PgRepositoryCheckRepository;
use crate::cleanup::CleanUpError;

/// Deletes, as of now, every check of a **Repository** a day old or more, which no cap counts
/// and whose answer serves nobody any more (spec #333, "The Repository check").
///
/// The hourly cleanup runs it (ADR 0011).
///
/// # Errors
///
/// [`CleanUpError`] when the database refused.
pub async fn clean_up(pool: &PgPool) -> Result<(), CleanUpError> {
    forget_old_checks(
        &PgRepositoryCheckRepository::new(pool),
        OffsetDateTime::now_utc(),
    )
    .await
    .map_err(|_| CleanUpError)
}
