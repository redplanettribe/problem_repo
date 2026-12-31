//! The hourly cleanup (ADR 0011): what `backend serve` runs every hour, which runs each
//! feature's own.

use sqlx::PgPool;

use crate::images::StoreAdapter;
use crate::{comments, images, members, problems, reports, solutions};

/// The cleanup could not finish. What failed is already in the log, and nothing is lost:
/// lookups ignore what it would have deleted, and the next run tries again.
#[derive(Debug, thiserror::Error)]
#[error("the cleanup could not finish")]
pub struct CleanUpError;

/// Runs the cleanup of each feature, as of now: Member login's, the departures' and the
/// blocks' (`members`, whose block list is keyed under `block_list_key`), the records of
/// **Removed** **Problems**' (`problems`), the **Reports**' (`reports`), the checks of
/// **Repositories**', the log of statements' and the records of **Removed** **Solutions**'
/// (`solutions`), the records of **Removed** **Comments**' and the **Votes** a rollback left on
/// their placeholders (`comments`), then the pictures' (`images`), which deletes the objects of
/// `store` no row points at.
///
/// `backend serve` runs it every hour (ADR 0011). One feature's cleanup that fails does not
/// stop the next.
///
/// # Errors
///
/// [`CleanUpError`] when the database or the store refused.
pub async fn clean_up(
    pool: &PgPool,
    store: &StoreAdapter,
    block_list_key: &members::BlockListKey,
) -> Result<(), CleanUpError> {
    let members = members::clean_up(pool, block_list_key).await;
    let problems = problems::clean_up(pool).await;
    let reports = reports::clean_up(pool).await;
    let solutions = solutions::clean_up(pool).await;
    let comments = comments::clean_up(pool).await;
    let images = images::clean_up(pool, store).await;
    members
        .and(problems)
        .and(reports)
        .and(solutions)
        .and(comments)
        .and(images)
}
