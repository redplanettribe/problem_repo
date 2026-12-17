use super::ports::ProblemRepository;
use crate::members::application::RepositoryError;
use crate::problems::ListedRemoval;

/// Applies again every removal of `removals`, the list the **Operator** saved before a database
/// backup was restored, so that the restore brings no erased **Problem** back (spec #249,
/// ADR 0022, ADR 0017).
///
/// First every number up to the highest listed is kept taken, so a new **Problem** cannot take
/// a **Removed** one's number although the backup never held it (ADR 0018). Then each listed
/// Problem the restored database holds is erased with its **Votes** and **Reports**, and its
/// record written with the listed date and reason, as
/// [`RemovalRecord::again`](crate::problems::RemovalRecord::again) builds it. A number already
/// recorded is skipped, and so is one the backup does not hold, whose record cannot be written
/// again: the list does not say when it was posted. Applying the list twice changes nothing
/// more. Answers how many Problems were erased again.
///
/// # Errors
///
/// [`RepositoryError`] when storage failed. The removals before the one that failed are
/// applied; applying the list again applies the rest.
pub async fn reapply_removals<P: ProblemRepository>(
    problems: &P,
    removals: &[ListedRemoval],
) -> Result<usize, RepositoryError> {
    if let Some(highest) = removals.iter().map(|removal| removal.number).max() {
        problems.keep_numbers_taken_through(highest).await?;
    }
    let mut removed_again = 0;
    for removal in removals {
        removed_again += usize::from(problems.remove_again(removal).await?);
    }
    Ok(removed_again)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use pollster::block_on;
    use time::{Duration, OffsetDateTime};

    use super::super::fakes::{InMemoryProblems, ana, beto, betos_problem};
    use super::super::ports::ProblemState;
    use super::*;
    use crate::members::application::fakes::NOW;
    use crate::problems::{Hiding, PostKind, RemovalRecord, Remover};
    use crate::reports::ReportReason;

    /// When the listed removals happened, after the backup was taken and before [`NOW`].
    const REMOVED_AT: OffsetDateTime = NOW.saturating_add(Duration::hours(2));

    fn listed(number: i64, reason: Option<ReportReason>) -> ListedRemoval {
        ListedRemoval {
            number,
            removed_at: REMOVED_AT,
            reason,
        }
    }

    fn reapply(problems: &InMemoryProblems, removals: &[ListedRemoval]) -> usize {
        block_on(reapply_removals(problems, removals)).unwrap()
    }

    #[test]
    fn a_listed_problem_the_backup_holds_is_erased_again_with_its_votes_and_reports() {
        let problems = betos_problem().with_vote(1, ana().id()).with_report(1);

        let removed_again = reapply(&problems, &[listed(1, None)]);

        assert_eq!(removed_again, 1);
        assert_eq!(problems.states(), []);
        assert_eq!(problems.posts(), []);
        assert_eq!(problems.votes(), []);
        assert_eq!(problems.reports(), Vec::<i64>::new());
        assert_eq!(
            problems.records(),
            [RemovalRecord::new(
                PostKind::Problem,
                1,
                NOW,
                Some(beto().id()),
                None,
                Remover::Poster(beto().id()),
                REMOVED_AT,
            )]
        );
    }

    #[test]
    fn a_maintainers_removal_is_recorded_again_with_its_reason_and_the_hide() {
        let hiding = Hiding::new(ReportReason::SpamOrAdvertising, "Sells something", NOW);
        let problems =
            InMemoryProblems::default().with_problem(4, ProblemState::Hidden(hiding.clone()));

        reapply(&problems, &[listed(4, Some(ReportReason::PersonalData))]);

        let maintainer = Remover::Maintainer(ReportReason::PersonalData);
        assert_eq!(
            problems.records(),
            [RemovalRecord::new(
                PostKind::Problem,
                4,
                NOW,
                None,
                Some(&hiding),
                maintainer,
                REMOVED_AT
            )]
        );
    }

    #[test]
    fn a_listed_number_already_recorded_is_skipped_and_a_second_run_changes_nothing() {
        let problems = betos_problem().with_problem(2, ProblemState::Shown);
        let removals = [listed(1, None), listed(2, Some(ReportReason::Other))];
        block_on(problems.remove_again(&removals[0])).unwrap();
        let recorded = problems.records();

        let removed_again = reapply(&problems, &removals);
        let records = problems.records();
        let again = reapply(&problems, &removals);

        assert_eq!(removed_again, 1);
        assert_eq!(records[0], recorded[0]);
        assert_eq!(again, 0);
        assert_eq!(problems.records(), records);
        assert_eq!(problems.states(), []);
    }

    #[test]
    fn a_listed_number_the_backup_never_held_is_skipped_and_stays_taken() {
        let problems = betos_problem();

        let removed_again = reapply(&problems, &[listed(9, None), listed(5, None)]);

        assert_eq!(removed_again, 0);
        assert_eq!(problems.records(), []);
        assert_eq!(problems.states(), [(1, ProblemState::Shown)]);
        assert_eq!(problems.next_number(), 10);
    }

    #[test]
    fn numbers_already_handed_out_past_the_listed_ones_stay_as_they_are() {
        let problems = betos_problem().with_problem(12, ProblemState::Shown);

        reapply(&problems, &[listed(3, None)]);

        assert_eq!(problems.next_number(), 13);
    }

    #[test]
    fn an_empty_list_changes_nothing() {
        let problems = betos_problem();

        assert_eq!(reapply(&problems, &[]), 0);
        assert_eq!(problems.states(), [(1, ProblemState::Shown)]);
        assert_eq!(problems.next_number(), 2);
    }

    #[test]
    fn a_failing_repository_is_an_error() {
        let problems = betos_problem();
        problems.fail();

        assert!(block_on(reapply_removals(&problems, &[listed(1, None)])).is_err());
    }
}
