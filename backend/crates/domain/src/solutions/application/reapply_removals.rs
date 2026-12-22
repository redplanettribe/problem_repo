use super::ports::SolutionRepository;
use crate::members::application::RepositoryError;
use crate::problems::ListedRemoval;

/// Applies again every removal of `removals`, the list of **Solutions** the **Operator** saved
/// before a database backup was restored, so that the restore brings no erased **Solution** back
/// (spec #333, ADR 0022, ADR 0017).
///
/// It does for them what the Problems feature's use case of the same name does for **Problems**:
/// every number up to the highest listed is kept taken first (ADR 0018), then each listed
/// Solution the restored database holds is erased with the statements about it and its
/// **Reports**, and its record written with the listed date and reason. A number already
/// recorded is skipped, and so is one the backup does not hold, whose record cannot be written
/// again: the list does not say when it was posted. Applying the list twice changes nothing
/// more. Answers how many Solutions were erased again.
///
/// # Errors
///
/// [`RepositoryError`] when storage failed. The removals before the one that failed are
/// applied; applying the list again applies the rest.
pub async fn reapply_removals<S: SolutionRepository>(
    solutions: &S,
    removals: &[ListedRemoval],
) -> Result<usize, RepositoryError> {
    if let Some(highest) = removals.iter().map(|removal| removal.number).max() {
        solutions.keep_numbers_taken_through(highest).await?;
    }
    let mut removed_again = 0;
    for removal in removals {
        removed_again += usize::from(solutions.remove_again(removal).await?);
    }
    Ok(removed_again)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use pollster::block_on;
    use time::{Duration, OffsetDateTime};

    use super::super::fakes::{InMemorySolutions, a_solution_by};
    use super::super::ports::SolutionPosting;
    use super::*;
    use crate::members::MemberId;
    use crate::members::application::fakes::{NOW, member};
    use crate::problems::{NewTagCap, PostKind, PostingCaps, RemovalRecord, Remover};
    use crate::reports::ReportReason;

    /// When the listed removals happened, after the backup was taken at [`NOW`].
    const REMOVED_AT: OffsetDateTime = NOW.saturating_add(Duration::hours(2));

    fn ana() -> MemberId {
        member(1, "ana").id()
    }

    /// Ana's **Solutions** numbered 1 and 2, posted at [`NOW`].
    fn two_solutions() -> InMemorySolutions {
        InMemorySolutions::default()
            .with_solution(a_solution_by(ana(), NOW), 7)
            .with_solution(a_solution_by(ana(), NOW), 7)
    }

    fn listed(number: i64, reason: Option<ReportReason>) -> ListedRemoval {
        ListedRemoval {
            number,
            removed_at: REMOVED_AT,
            reason,
        }
    }

    fn reapply(solutions: &InMemorySolutions, removals: &[ListedRemoval]) -> usize {
        block_on(reapply_removals(solutions, removals)).unwrap()
    }

    /// The record of Ana's **Solution** numbered `number`, removed by `remover`.
    fn record(number: i64, remover: Remover) -> RemovalRecord {
        RemovalRecord::new(
            PostKind::Solution,
            number,
            NOW,
            Some(ana()),
            None,
            remover,
            REMOVED_AT,
        )
    }

    fn numbers(solutions: &InMemorySolutions) -> Vec<i64> {
        let states = solutions.states();
        states.into_iter().map(|(number, _)| number).collect()
    }

    /// The number the next **Solution** posted takes.
    fn next_number(solutions: &InMemorySolutions) -> i64 {
        let mut solution = a_solution_by(ana(), NOW + Duration::days(3));
        solution.repository.host_repository_id = 77;
        let caps = PostingCaps::POSTS.in_force(NOW - Duration::days(30), NOW + Duration::days(3));
        match block_on(solutions.post(&solution, 7, &caps, &NewTagCap::at(NOW))).unwrap() {
            SolutionPosting::Posted { number, .. } => number,
            refused => panic!("{refused:?}"),
        }
    }

    #[test]
    fn each_listed_solution_is_erased_again_as_it_was_and_the_others_stay() {
        let solutions = two_solutions().with_solution(a_solution_by(ana(), NOW), 7);
        let spam = ReportReason::SpamOrAdvertising;

        let removed_again = reapply(&solutions, &[listed(1, None), listed(2, Some(spam))]);

        assert_eq!(removed_again, 2);
        assert_eq!(numbers(&solutions), [3]);
        assert_eq!(
            solutions.records(),
            [
                record(1, Remover::Poster(ana())),
                record(2, Remover::Maintainer(spam)),
            ]
        );
    }

    #[test]
    fn a_second_run_changes_nothing() {
        let solutions = two_solutions();
        let removals = [listed(1, None)];
        reapply(&solutions, &removals);
        let records = solutions.records();

        assert_eq!(reapply(&solutions, &removals), 0);
        assert_eq!(solutions.records(), records);
        assert_eq!(numbers(&solutions), [2]);
    }

    #[test]
    fn a_listed_number_the_backup_never_held_is_skipped_and_stays_taken() {
        let solutions = two_solutions();

        assert_eq!(reapply(&solutions, &[listed(9, None), listed(5, None)]), 0);

        assert_eq!(solutions.records(), []);
        assert_eq!(numbers(&solutions), [1, 2]);
        assert_eq!(next_number(&solutions), 10);
    }

    #[test]
    fn a_failing_repository_is_an_error() {
        let solutions = two_solutions();
        solutions.fail();

        let reapplied = block_on(reapply_removals(&solutions, &[listed(1, None)]));

        assert_eq!(reapplied, Err(RepositoryError));
    }
}
