use time::OffsetDateTime;

use super::ports::ProblemRepository;
use crate::members::application::RepositoryError;
use crate::problems::POSTER_KEPT_FOR;

/// Lets the records of **Removed** **Problems** forget their posters, as of `now` (spec #249,
/// ADR 0022): the poster is cleared from the record of each Problem posted more than
/// [`POSTER_KEPT_FOR`] ago, the longest window a posting cap looks back, so a record names a
/// **Member** exactly as long as a cap can count it toward them. The records themselves are
/// never deleted.
///
/// The hourly cleanup runs it (ADR 0011).
///
/// # Errors
///
/// [`RepositoryError`] when storage failed; the next run does it.
pub async fn forget_old_posters<P: ProblemRepository>(
    problems: &P,
    now: OffsetDateTime,
) -> Result<(), RepositoryError> {
    problems.forget_posters_before(now - POSTER_KEPT_FOR).await
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use pollster::block_on;
    use time::Duration;
    use uuid::Uuid;

    use super::super::fakes::{InMemoryProblems, ana, site};
    use super::super::post_problem::{PostingRequest, post_problem};
    use super::super::remove_problem::remove_problem;
    use super::*;
    use crate::images::application::fakes::InMemoryStore;
    use crate::members::application::fakes::{InMemoryOperator, NOW};
    use crate::problems::{RemovalRecord, Remover};

    /// Ana posts a **Problem** titled `title` under the id `seed` at `at`, which must be
    /// stored.
    fn ana_posts(problems: &InMemoryProblems, seed: u128, title: &str, at: OffsetDateTime) {
        let ana = ana();
        let request = PostingRequest {
            member: &ana,
            consent_version: 1,
            id: Uuid::from_u128(seed),
            title,
            description: "What happens.",
            place: None,
            categories: &["salud"],
            tags: "",
        };
        let operator = InMemoryOperator::default();
        block_on(post_problem(
            &site(),
            problems,
            problems,
            &operator,
            request,
            at,
        ))
        .unwrap();
    }

    /// Ana's two **Problems**, posted at [`NOW`] and two minutes later, both removed by her
    /// a minute after the second.
    fn two_removed() -> InMemoryProblems {
        let problems = InMemoryProblems::default();
        ana_posts(&problems, 1, "No bus after ten", NOW);
        ana_posts(
            &problems,
            2,
            "No clinic on Saturdays",
            NOW + Duration::minutes(2),
        );
        let removed_at = NOW + Duration::minutes(3);
        for number in [1, 2] {
            let remover = Remover::Poster(ana().id());
            block_on(remove_problem(
                &problems,
                &InMemoryStore::default(),
                number,
                remover,
                removed_at,
            ))
            .unwrap();
        }
        problems
    }

    fn posters(problems: &InMemoryProblems) -> Vec<(i64, bool)> {
        problems
            .records()
            .iter()
            .map(|record| (record.number(), record.posted_by().is_some()))
            .collect()
    }

    #[test]
    fn the_poster_is_forgotten_once_the_problem_was_posted_more_than_a_day_ago_and_kept_before() {
        let problems = two_removed();
        assert_eq!(posters(&problems), [(1, true), (2, true)]);

        // The first was posted a day and two minutes ago, the second exactly a day ago.
        let now = NOW + Duration::minutes(2) + POSTER_KEPT_FOR;
        block_on(forget_old_posters(&problems, now)).unwrap();

        assert_eq!(posters(&problems), [(1, false), (2, true)]);
    }

    #[test]
    fn the_records_stay_once_their_posters_are_forgotten() {
        let problems = two_removed();
        let before = problems.records();

        block_on(forget_old_posters(&problems, NOW + Duration::days(30))).unwrap();

        let numbers: Vec<_> = problems
            .records()
            .iter()
            .map(RemovalRecord::number)
            .collect();
        assert_eq!(numbers, [1, 2]);
        assert_eq!(problems.records()[0].posted_at(), before[0].posted_at());
        assert_eq!(posters(&problems), [(1, false), (2, false)]);
    }

    #[test]
    fn a_failing_repository_is_an_error() {
        let problems = two_removed();
        problems.fail();

        let forgotten = block_on(forget_old_posters(&problems, NOW + Duration::days(2)));

        assert_eq!(forgotten, Err(RepositoryError));
    }
}
