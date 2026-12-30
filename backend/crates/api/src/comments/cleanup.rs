use domain::comments::application::{delete_votes_on_placeholders, forget_old_posters};
use sqlx::PgPool;
use time::OffsetDateTime;

use super::infrastructure::{PgCommentRepository, PgCommentVoteRepository};
use crate::cleanup::CleanUpError;

/// The **Comments'** part of the hourly cleanup, as of now. The records of **Removed** **Comments**
/// forget who posted them (spec #480, ADR 0022): cleared from the record of each one written more
/// than 24 hours ago, once no cap on commenting can count it. The records themselves stay.
/// Any **Vote** a rollback left on a placeholder goes (spec #516, "Rollback"). One that fails does
/// not stop the other.
///
/// The hourly cleanup runs it (ADR 0011).
///
/// # Errors
///
/// [`CleanUpError`] when the database refused.
pub async fn clean_up(pool: &PgPool) -> Result<(), CleanUpError> {
    let posters =
        forget_old_posters(&PgCommentRepository::new(pool), OffsetDateTime::now_utc()).await;
    let votes = delete_votes_on_placeholders(&PgCommentVoteRepository::new(pool)).await;
    posters.and(votes).map_err(|_| CleanUpError)
}
