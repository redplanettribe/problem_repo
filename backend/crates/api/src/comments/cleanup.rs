use domain::comments::application::forget_old_posters;
use sqlx::PgPool;
use time::OffsetDateTime;

use super::infrastructure::PgCommentRepository;
use crate::cleanup::CleanUpError;

/// The **Comments'** part of the hourly cleanup, as of now. The records of **Removed** **Comments**
/// forget who posted them (spec #480, ADR 0022): cleared from the record of each one written more
/// than 24 hours ago, once no cap on commenting can count it. The records themselves stay.
///
/// The hourly cleanup runs it (ADR 0011).
///
/// # Errors
///
/// [`CleanUpError`] when the database refused.
pub async fn clean_up(pool: &PgPool) -> Result<(), CleanUpError> {
    forget_old_posters(&PgCommentRepository::new(pool), OffsetDateTime::now_utc())
        .await
        .map_err(|_| CleanUpError)
}
