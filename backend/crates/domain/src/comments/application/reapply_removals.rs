use super::ports::CommentRepository;
use crate::members::application::RepositoryError;
use crate::problems::ListedRemoval;

/// Applies again every removal of `removals`, the list of **Comments** the **Operator** saved before
/// a database backup was restored, so that the restore brings no erased **Comment** back (spec #480,
/// "Commands"; ADR 0022, ADR 0017).
///
/// It does for them what the Problems feature's use case of the same name does for **Problems**:
/// every number up to the highest listed is kept taken first (ADR 0029), then each listed
/// **Comment** the restored database holds is erased alone with its **Votes** and its **Reports**, and
/// its record written with the listed date and reason. A **Reply** that went with its **Comment** is listed
/// itself, so a placeholder is left exactly where a **Reply** stays. A number already recorded is
/// skipped, and so is one the backup does not hold, whose record cannot be written again: the list
/// does not say when it was written. Applying the list twice changes nothing more. Answers how many
/// **Comments** were erased again.
///
/// # Errors
///
/// [`RepositoryError`] when storage failed. The removals before the one that failed are
/// applied; applying the list again applies the rest.
pub async fn reapply_removals<C: CommentRepository>(
    comments: &C,
    removals: &[ListedRemoval],
) -> Result<usize, RepositoryError> {
    if let Some(highest) = removals.iter().map(|removal| removal.number).max() {
        comments.keep_numbers_taken_through(highest).await?;
    }
    let mut removed_again = 0;
    for removal in removals {
        removed_again += usize::from(comments.remove_again(removal).await?);
    }
    Ok(removed_again)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use pollster::block_on;
    use time::{Duration, OffsetDateTime};

    use super::super::fakes::InMemoryComments;
    use super::*;
    use crate::comments::CommentState::{self, Placeholder, Shown};
    use crate::members::Member;
    use crate::members::application::fakes::{NOW, member};
    use crate::problems::PostNumber;
    use crate::reports::ReportReason;

    const PROBLEM: PostNumber = PostNumber::problem(1);

    /// When the listed removals happened, after the backup was taken at [`NOW`].
    const REMOVED_AT: OffsetDateTime = NOW.saturating_add(Duration::hours(2));

    fn ana() -> Member {
        member(1, "ana")
    }

    /// Ana's **Comment** numbered 1, with her **Replies** 2 and 3, and her **Comment** 4.
    fn restored() -> InMemoryComments {
        InMemoryComments::default()
            .with_post(PROBLEM)
            .with_comment_by(&ana(), PROBLEM, None, Shown)
            .with_comment_by(&ana(), PROBLEM, Some(1), Shown)
            .with_comment_by(&ana(), PROBLEM, Some(1), Shown)
            .with_comment_by(&ana(), PROBLEM, None, Shown)
    }

    fn listed(number: i64, reason: Option<ReportReason>) -> ListedRemoval {
        ListedRemoval {
            number,
            removed_at: REMOVED_AT,
            reason,
        }
    }

    fn reapply(comments: &InMemoryComments, removals: &[ListedRemoval]) -> usize {
        block_on(reapply_removals(comments, removals)).unwrap()
    }

    /// The number and the state of each row, in order.
    fn rows(comments: &InMemoryComments) -> Vec<(i64, CommentState)> {
        let rows = comments.comments().into_iter();
        rows.map(|kept| (kept.number, kept.state)).collect()
    }

    #[test]
    fn a_listed_comment_leaves_its_record_and_a_placeholder_while_a_reply_stays() {
        let comments = restored();
        let spam = ReportReason::SpamOrAdvertising;

        let removed_again = reapply(
            &comments,
            &[listed(1, None), listed(2, None), listed(4, Some(spam))],
        );

        assert_eq!(removed_again, 3);
        assert_eq!(rows(&comments), [(1, Placeholder), (3, Shown)]);
        let records: Vec<_> = comments
            .records()
            .iter()
            .map(|record| {
                assert_eq!(record.removed_at(), REMOVED_AT);
                assert_eq!(record.posted_by(), Some(ana().id()));
                (record.number(), record.removed_reason())
            })
            .collect();
        assert_eq!(records, [(1, None), (2, None), (4, Some(spam))]);
    }

    #[test]
    fn one_listed_with_every_reply_leaves_no_row_in_whichever_order_they_come() {
        for order in [[1, 2, 3], [3, 1, 2], [2, 3, 1]] {
            let comments = restored();

            assert_eq!(reapply(&comments, &order.map(|one| listed(one, None))), 3);

            assert_eq!(rows(&comments), [(4, Shown)], "{order:?}");
        }
    }

    #[test]
    fn a_second_run_changes_nothing() {
        let comments = restored();
        let removals = [listed(1, None), listed(4, None)];
        reapply(&comments, &removals);
        let (left, records) = (rows(&comments), comments.records());

        assert_eq!(reapply(&comments, &removals), 0);

        assert_eq!(rows(&comments), left);
        assert_eq!(comments.records(), records);
    }

    #[test]
    fn a_listed_number_the_backup_never_held_is_skipped_and_stays_taken() {
        let comments = restored();

        assert_eq!(reapply(&comments, &[listed(9, None), listed(7, None)]), 0);

        assert_eq!(comments.records(), []);
        assert_eq!(comments.next_number(), 10);
    }

    #[test]
    fn an_empty_list_changes_nothing() {
        let comments = restored();

        assert_eq!(reapply(&comments, &[]), 0);

        assert_eq!(rows(&comments).len(), 4);
        assert_eq!(comments.next_number(), 5);
    }

    #[test]
    fn a_failing_repository_is_an_error() {
        let comments = restored();
        comments.fail();

        let reapplied = block_on(reapply_removals(&comments, &[listed(1, None)]));

        assert_eq!(reapplied, Err(RepositoryError));
    }
}
