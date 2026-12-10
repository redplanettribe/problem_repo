use domain::members::application::{
    delete_ended_sessions, delete_expired_login_attempts, delete_old_send_records,
};
use sqlx::PgPool;
use time::OffsetDateTime;

use super::infrastructure::{PgLoginAttemptRepository, PgSessionRepository};

/// The cleanup could not finish. What failed is already in the log, and nothing is lost:
/// lookups ignore what it would have deleted, and the next run tries again.
#[derive(Debug, thiserror::Error)]
#[error("the cleanup could not finish")]
pub struct CleanUpError;

/// Deletes what Member login no longer uses, as of now: the sessions that have ended, the
/// login attempts whose **Login code** ran out unverified, the **Pending logins** older than
/// an hour, and the records of **Login codes** sent more than 24 hours ago, which no cap
/// counts any more.
///
/// `backend serve` runs it every hour (ADR 0011). One deletion that fails does not stop the
/// next.
///
/// # Errors
///
/// [`CleanUpError`] when the database refused.
pub async fn clean_up(pool: &PgPool) -> Result<(), CleanUpError> {
    let now = OffsetDateTime::now_utc();
    let sessions = delete_ended_sessions(&PgSessionRepository::new(pool), now).await;
    let attempts = PgLoginAttemptRepository::new(pool);
    let login_attempts = delete_expired_login_attempts(&attempts, now).await;
    let send_records = delete_old_send_records(&attempts, now).await;
    sessions
        .and(login_attempts)
        .and(send_records)
        .map_err(|_| CleanUpError)
}
