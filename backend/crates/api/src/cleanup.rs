//! The hourly cleanup (ADR 0011): what `backend serve` runs every hour, which runs each
//! feature's own.

use sqlx::PgPool;

use crate::{members, reports};

/// The cleanup could not finish. What failed is already in the log, and nothing is lost:
/// lookups ignore what it would have deleted, and the next run tries again.
#[derive(Debug, thiserror::Error)]
#[error("the cleanup could not finish")]
pub struct CleanUpError;

/// Runs the cleanup of each feature, as of now: Member login's and the departures'
/// (`members`), then the **Reports**' (`reports`).
///
/// `backend serve` runs it every hour (ADR 0011). One feature's cleanup that fails does not
/// stop the next.
///
/// # Errors
///
/// [`CleanUpError`] when the database refused.
pub async fn clean_up(pool: &PgPool) -> Result<(), CleanUpError> {
    let members = members::clean_up(pool).await;
    let reports = reports::clean_up(pool).await;
    members.and(reports)
}
