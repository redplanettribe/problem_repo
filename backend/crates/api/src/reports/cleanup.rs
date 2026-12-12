use domain::reports::application::forget_old_reports;
use sqlx::PgPool;
use time::OffsetDateTime;

use super::infrastructure::PgReportRepository;
use crate::cleanup::CleanUpError;

/// Lets the stored **Reports** age, as of now (spec #202): the client of one received 24
/// hours ago or more is cleared, and one received a calendar year ago or more is deleted.
///
/// The hourly cleanup runs it (ADR 0011).
///
/// # Errors
///
/// [`CleanUpError`] when the database refused.
pub async fn clean_up(pool: &PgPool) -> Result<(), CleanUpError> {
    forget_old_reports(&PgReportRepository::new(pool), OffsetDateTime::now_utc())
        .await
        .map_err(|_| CleanUpError)
}
