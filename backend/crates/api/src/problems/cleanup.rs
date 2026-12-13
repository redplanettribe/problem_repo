use domain::problems::application::forget_old_posters;
use sqlx::PgPool;
use time::OffsetDateTime;

use super::infrastructure::PgProblemRepository;
use crate::cleanup::CleanUpError;

/// Lets the records of **Removed** **Problems** forget their posters, as of now (spec #249,
/// ADR 0022): the poster is cleared from the record of each Problem posted more than 24 hours
/// ago, once no posting cap can count it. The records themselves stay.
///
/// The hourly cleanup runs it (ADR 0011).
///
/// # Errors
///
/// [`CleanUpError`] when the database refused.
pub async fn clean_up(pool: &PgPool) -> Result<(), CleanUpError> {
    forget_old_posters(&PgProblemRepository::new(pool), OffsetDateTime::now_utc())
        .await
        .map(|_| ())
        .map_err(|_| CleanUpError)
}
