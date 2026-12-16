use time::OffsetDateTime;

use super::ports::SolutionRepository;
use crate::members::application::RepositoryError;
use crate::solutions::STATEMENTS_LOGGED_FOR;

/// Deletes from the log, as of `now`, every statement that a **Solution** addresses a **Problem**
/// made [`STATEMENTS_LOGGED_FOR`] ago or more: the cap counts it no longer (spec #333). The
/// statements themselves stay.
///
/// The hourly cleanup runs it (ADR 0011).
///
/// # Errors
///
/// [`RepositoryError`] when storage failed; the next run deletes them.
pub async fn forget_old_statements<S: SolutionRepository>(
    solutions: &S,
    now: OffsetDateTime,
) -> Result<(), RepositoryError> {
    solutions
        .delete_logged_statements(now - STATEMENTS_LOGGED_FOR)
        .await
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use pollster::block_on;
    use time::Duration;

    use super::super::fakes::InMemorySolutions;
    use super::*;
    use crate::members::application::fakes::{NOW, member};

    #[test]
    fn exactly_the_statements_logged_a_day_ago_or_more_are_deleted() {
        let ana = member(1, "ana").id();
        let just_kept = NOW - Duration::hours(24) + Duration::SECOND;
        let solutions = InMemorySolutions::default().with_logged_at(
            ana,
            [
                NOW - Duration::days(3),
                NOW - Duration::hours(24),
                just_kept,
                NOW,
            ],
        );

        block_on(forget_old_statements(&solutions, NOW)).unwrap();

        assert_eq!(solutions.logged(), [(ana, just_kept), (ana, NOW)]);
    }

    #[test]
    fn a_repository_that_fails_is_an_error() {
        let solutions = InMemorySolutions::default();
        solutions.fail();

        assert_eq!(
            block_on(forget_old_statements(&solutions, NOW)),
            Err(RepositoryError)
        );
    }
}
