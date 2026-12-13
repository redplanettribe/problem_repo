//! The hourly cleanup (ADR 0011): what `backend serve` runs every hour, which runs each
//! feature's own.

use sqlx::PgPool;

use crate::{members, problems, reports};

/// The cleanup could not finish. What failed is already in the log, and nothing is lost:
/// lookups ignore what it would have deleted, and the next run tries again.
#[derive(Debug, thiserror::Error)]
#[error("the cleanup could not finish")]
pub struct CleanUpError;

/// Runs the cleanup of each feature, as of now: Member login's, the departures' and the
/// blocks' (`members`, whose block list is keyed under `block_list_key`), the records of
/// **Removed** **Problems**' (`problems`), then the **Reports**' (`reports`).
///
/// `backend serve` runs it every hour (ADR 0011). One feature's cleanup that fails does not
/// stop the next.
///
/// # Errors
///
/// [`CleanUpError`] when the database refused.
pub async fn clean_up(
    pool: &PgPool,
    block_list_key: &members::BlockListKey,
) -> Result<(), CleanUpError> {
    let members = members::clean_up(pool, block_list_key).await;
    let problems = problems::clean_up(pool).await;
    let reports = reports::clean_up(pool).await;
    members.and(problems).and(reports)
}
