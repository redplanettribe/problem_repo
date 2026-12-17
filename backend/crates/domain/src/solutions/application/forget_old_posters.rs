use time::OffsetDateTime;

use super::ports::SolutionRepository;
use crate::members::application::RepositoryError;
use crate::problems::POSTER_KEPT_FOR;

/// Lets the records of **Removed** **Solutions** forget their posters, as of `now`, as those of
/// **Removed** **Problems** do (ADR 0022): the poster is cleared from the record of each
/// **Solution** posted more than [`POSTER_KEPT_FOR`] ago, once no posting cap can count it toward
/// them. The records themselves are never deleted.
///
/// The hourly cleanup runs it (ADR 0011).
///
/// # Errors
///
/// [`RepositoryError`] when storage failed; the next run does it.
pub async fn forget_old_posters<S: SolutionRepository>(
    solutions: &S,
    now: OffsetDateTime,
) -> Result<(), RepositoryError> {
    solutions.forget_posters_before(now - POSTER_KEPT_FOR).await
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
    fn the_poster_is_forgotten_once_the_solution_was_posted_more_than_a_day_ago_and_kept_before() {
        let ana = member(1, "ana").id();
        let a_day_ago = NOW - Duration::hours(24);
        let solutions = InMemorySolutions::default()
            .with_removed_at(ana, [a_day_ago - Duration::SECOND, a_day_ago]);

        block_on(forget_old_posters(&solutions, NOW)).unwrap();

        let posters: Vec<_> = solutions
            .records()
            .iter()
            .map(|record| (record.number(), record.posted_by()))
            .collect();
        assert_eq!(posters, [(1, None), (2, Some(ana))]);
    }

    #[test]
    fn a_repository_that_fails_is_an_error() {
        let solutions = InMemorySolutions::default();
        solutions.fail();

        assert_eq!(
            block_on(forget_old_posters(&solutions, NOW)),
            Err(RepositoryError)
        );
    }
}
