use time::OffsetDateTime;

use super::ports::RepositoryCheckRepository;
use crate::members::application::RepositoryError;
use crate::solutions::CHECKS_KEPT_FOR;

/// Deletes, as of `now`, every check of a **Repository** asked for [`CHECKS_KEPT_FOR`] ago or
/// more: no cap counts it and its answer serves nobody any more (spec #333).
///
/// The hourly cleanup runs it (ADR 0011).
///
/// # Errors
///
/// [`RepositoryError`] when storage failed; the next run deletes them.
pub async fn forget_old_checks<C: RepositoryCheckRepository>(
    checks: &C,
    now: OffsetDateTime,
) -> Result<(), RepositoryError> {
    checks.delete_checks(now - CHECKS_KEPT_FOR).await
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use pollster::block_on;
    use time::Duration;

    use super::super::fakes::InMemoryChecks;
    use super::*;
    use crate::members::application::fakes::{NOW, member};

    #[test]
    fn exactly_the_checks_a_day_old_or_more_are_deleted() {
        let ana = member(1, "ana").id();
        let just_kept = NOW - Duration::hours(24) + Duration::SECOND;
        let checks = InMemoryChecks::default().with_checks_at(
            ana,
            [
                NOW - Duration::days(3),
                NOW - Duration::hours(24),
                just_kept,
                NOW,
            ],
        );

        block_on(forget_old_checks(&checks, NOW)).unwrap();

        assert_eq!(checks.checked_at(), [just_kept, NOW]);
    }

    #[test]
    fn a_repository_that_fails_is_an_error() {
        let checks = InMemoryChecks::default();
        checks.fail();

        assert_eq!(
            block_on(forget_old_checks(&checks, NOW)),
            Err(RepositoryError)
        );
    }
}
