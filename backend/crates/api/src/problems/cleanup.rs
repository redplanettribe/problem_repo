use domain::problems::PostKind;
use domain::problems::application::{clean_up_tags, forget_old_posters};
use sqlx::PgPool;
use time::OffsetDateTime;

use super::infrastructure::{PgPostRepository, PgTagRepository};
use crate::cleanup::CleanUpError;

/// The **Problems'** part of the hourly cleanup, as of now. The records of **Removed**
/// **Problems** forget their posters (spec #249, ADR 0022): the poster is cleared from the
/// record of each Problem posted more than 24 hours ago, once no posting cap can count it, and
/// the records themselves stay. The log of **Tags** created forgets what is more than a day
/// old, and every Tag no post carries is deleted (spec #311), as [`clean_up_tags`] does.
///
/// The hourly cleanup runs it (ADR 0011). One step that fails does not stop the other.
///
/// # Errors
///
/// [`CleanUpError`] when the database refused.
pub async fn clean_up(pool: &PgPool) -> Result<(), CleanUpError> {
    let now = OffsetDateTime::now_utc();
    let posters = forget_old_posters(&PgPostRepository::new(pool), PostKind::Problem, now).await;
    let tags = clean_up_tags(&PgTagRepository::new(pool), now).await;
    if let Ok(deleted @ 1..) = tags {
        tracing::info!(deleted, "the cleanup deleted Tags no post carries");
    }
    posters.and(tags.map(|_| ())).map_err(|_| CleanUpError)
}
