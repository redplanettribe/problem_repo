use domain::members::application::delete_ended_sessions;
use sqlx::PgPool;
use time::OffsetDateTime;

use super::infrastructure::PgSessionRepository;

/// The cleanup could not finish. What failed is already in the log, and nothing is lost:
/// lookups ignore what it would have deleted, and the next run tries again.
#[derive(Debug, thiserror::Error)]
#[error("the cleanup could not finish")]
pub struct CleanUpError;

/// Deletes what Member login no longer uses, as of now: today, the sessions that have ended.
///
/// `backend serve` runs it every hour (ADR 0011).
///
/// # Errors
///
/// [`CleanUpError`] when the database refused.
pub async fn clean_up(pool: &PgPool) -> Result<(), CleanUpError> {
    let now = OffsetDateTime::now_utc();
    delete_ended_sessions(&PgSessionRepository::new(pool), now)
        .await
        .map_err(|_| CleanUpError)
}
