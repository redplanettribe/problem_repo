use domain::problems::PostKind;
use domain::problems::application::forget_old_posters;
use domain::solutions::application::{forget_old_checks, forget_old_statements};
use sqlx::PgPool;
use time::OffsetDateTime;

use super::infrastructure::{PgRepositoryCheckRepository, PgSolutionRepository};
use crate::cleanup::CleanUpError;
use crate::problems::PgPostRepository;

/// Deletes, as of now, what a cap counted a day ago or more: every check of a **Repository** that
/// old, whose answer serves nobody any more, and from the log every statement that a **Solution**
/// addresses a **Problem** (spec #333). The statements themselves stay. The records of **Removed**
/// **Solutions** forget their posters, as those of **Problems** do (ADR 0022).
///
/// The hourly cleanup runs it (ADR 0011). One step that fails does not stop the others.
///
/// # Errors
///
/// [`CleanUpError`] when the database refused.
pub async fn clean_up(pool: &PgPool) -> Result<(), CleanUpError> {
    let now = OffsetDateTime::now_utc();
    let checks = forget_old_checks(&PgRepositoryCheckRepository::new(pool), now).await;
    let statements = forget_old_statements(&PgSolutionRepository::new(pool), now).await;
    let posters = forget_old_posters(&PgPostRepository::new(pool), PostKind::Solution, now).await;
    checks
        .and(statements)
        .and(posters)
        .map_err(|_| CleanUpError)
}
