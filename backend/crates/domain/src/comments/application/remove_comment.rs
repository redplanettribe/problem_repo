use time::OffsetDateTime;

use super::ports::{CommentRemoving, CommentRepository, RemovedComment};
use crate::comments::Reach;
use crate::members::application::RepositoryError;
use crate::problems::Remover;
use crate::reports::ReportReason;

/// What became of a removal that was not refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommentRemoved {
    /// The **Comment** was erased, and this is what went and what stayed.
    Removed(RemovedComment),
    /// The **Member** removing had already removed it, as when "Sí, eliminar" is pressed twice;
    /// nothing changed.
    AlreadyRemoved,
}

/// Why a **Comment** was not removed. Nothing changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum RemoveCommentError {
    /// No **Comment** this remover may remove has the number: to a **Member**, someone else's, one
    /// posted by nobody, or one whose record has forgotten them is no **Comment**, and to anyone a
    /// placeholder is none.
    #[error("no Comment this remover may remove has that number")]
    NoComment,
    /// The **Member** left the site while removing.
    #[error("the Member left the site")]
    NoMember,
    /// Storage failed.
    #[error(transparent)]
    Repository(#[from] RepositoryError),
}

/// `remover` erases the **Comment** numbered `number`, a **Reply** or not, at `now` (spec #480,
/// "Removing"; ADR 0022): its text, its **Votes** and its **Reports** go at once, and a record with
/// no text is left, as [`CommentRemovalRecord::new`](crate::comments::CommentRemovalRecord::new) builds it.
/// The **Replies** under it are other **Members'** words and stay, under a placeholder.
///
/// The **Member** it is posted by removes it, **Hidden** or not, and under a **Hidden** **Post**
/// too. Neither their consent to the **Privacy notice** in force nor `may_write` is asked: removing
/// only takes content off the site, so a **Blocked** **Member** and one on an older consent both
/// remove (ADR 0020). Whoever posted the **Post** removes no **Comment** but their own. A
/// maintainer removes any **Comment**, for a reason.
///
/// # Errors
///
/// [`RemoveCommentError`]: no **Comment** this remover may remove has the number, the **Member**
/// left the site meanwhile, or storage failed.
pub async fn remove_comment<C: CommentRepository>(
    comments: &C,
    number: i64,
    remover: Remover,
    now: OffsetDateTime,
) -> Result<CommentRemoved, RemoveCommentError> {
    remove(comments, number, remover, Reach::Alone, now).await
}

/// A maintainer erases the **Comment** numbered `number` with every **Reply** under it, whoever
/// posted them, for `reason` at `now`, so that no placeholder is left. Each leaves a record of its
/// own. Only a maintainer does, since the **Replies** are other **Members'** words.
///
/// # Errors
///
/// [`RemoveCommentError`], as [`remove_comment`] answers a maintainer.
pub async fn remove_comment_with_replies<C: CommentRepository>(
    comments: &C,
    number: i64,
    reason: ReportReason,
    now: OffsetDateTime,
) -> Result<CommentRemoved, RemoveCommentError> {
    let maintainer = Remover::Maintainer(reason);
    remove(comments, number, maintainer, Reach::WithReplies, now).await
}

async fn remove<C: CommentRepository>(
    comments: &C,
    number: i64,
    remover: Remover,
    reach: Reach,
    now: OffsetDateTime,
) -> Result<CommentRemoved, RemoveCommentError> {
    match comments.remove(number, remover, reach, now).await? {
        CommentRemoving::Removed(removed) => Ok(CommentRemoved::Removed(removed)),
        CommentRemoving::AlreadyRemoved => Ok(CommentRemoved::AlreadyRemoved),
        CommentRemoving::NoComment => Err(RemoveCommentError::NoComment),
        CommentRemoving::NoMember => Err(RemoveCommentError::NoMember),
    }
}

#[cfg(test)]
mod tests {
    //! A **Blocked** **Member** and one on an older consent are not set up here: the use case is
    //! handed neither the **Members** nor the consent, so neither can refuse a removal. The tests
    //! over Postgres remove as both.

    #![allow(clippy::unwrap_used)]

    use pollster::block_on;

    use super::super::fakes::InMemoryComments;
    use super::*;
    use crate::comments::CommentState::{self, Hidden, Placeholder, Shown};
    use crate::members::Member;
    use crate::members::application::fakes::{NOW, member};
    use crate::problems::PostNumber;

    const PROBLEM: PostNumber = PostNumber::problem(1);
    const REASON: ReportReason = ReportReason::SpamOrAdvertising;

    fn ana() -> Member {
        member(1, "ana")
    }

    fn beto() -> Member {
        member(2, "beto")
    }

    /// Ana's **Comment**, numbered 1, with nothing under it.
    fn anas_comment() -> InMemoryComments {
        InMemoryComments::default()
            .with_post(PROBLEM)
            .with_comment_by(&ana(), PROBLEM, None, Shown)
    }

    /// Ana's **Comment**, numbered 1, with a **Reply** by Beto and one by Ana, 2 and 3.
    fn anas_comment_with_replies() -> InMemoryComments {
        anas_comment()
            .with_comment_by(&beto(), PROBLEM, Some(1), Shown)
            .with_comment_by(&ana(), PROBLEM, Some(1), Shown)
    }

    fn remove_as(
        comments: &InMemoryComments,
        number: i64,
        member: &Member,
    ) -> Result<CommentRemoved, RemoveCommentError> {
        let remover = Remover::Poster(member.id());
        block_on(remove_comment(comments, number, remover, NOW))
    }

    fn removed(replies: u64, leaves_placeholder: bool) -> CommentRemoved {
        CommentRemoved::Removed(RemovedComment {
            replies,
            reports: 0,
            leaves_placeholder,
        })
    }

    /// The number and the state of each row, in order.
    fn rows(comments: &InMemoryComments) -> Vec<(i64, CommentState)> {
        let rows = comments.comments().into_iter();
        rows.map(|kept| (kept.number, kept.state)).collect()
    }

    /// The number, who posted it and the reason of each record, in order.
    fn records(
        comments: &InMemoryComments,
    ) -> Vec<(i64, Option<crate::members::MemberId>, Option<ReportReason>)> {
        let records = comments.records().into_iter();
        records
            .map(|record| (record.number(), record.posted_by(), record.removed_reason()))
            .collect()
    }

    #[test]
    fn a_comment_with_no_replies_leaves_its_record_and_no_row() {
        let comments = anas_comment();

        let removal = remove_as(&comments, 1, &ana());

        assert_eq!(removal, Ok(removed(0, false)));
        assert_eq!(rows(&comments), []);
        assert_eq!(records(&comments), [(1, Some(ana().id()), None)]);
    }

    #[test]
    fn a_comment_with_replies_leaves_a_placeholder_that_goes_with_the_last_of_them() {
        let comments = anas_comment_with_replies();

        assert_eq!(remove_as(&comments, 1, &ana()), Ok(removed(0, true)));
        assert_eq!(rows(&comments), [(1, Placeholder), (2, Shown), (3, Shown)]);

        assert_eq!(remove_as(&comments, 2, &beto()), Ok(removed(0, false)));
        assert_eq!(rows(&comments), [(1, Placeholder), (3, Shown)]);

        assert_eq!(remove_as(&comments, 3, &ana()), Ok(removed(0, false)));
        assert_eq!(rows(&comments), []);
        // One for each Comment, and none more for the placeholder.
        let numbers: Vec<_> = records(&comments).iter().map(|record| record.0).collect();
        assert_eq!(numbers, [1, 2, 3]);
    }

    #[test]
    fn the_votes_on_what_is_removed_go_in_each_way_and_those_on_the_rest_stay() {
        // Ana's Comment with its two Replies, and one of Beto's, each with a Vote of both.
        let voted = || {
            let comments =
                anas_comment_with_replies().with_comment_by(&beto(), PROBLEM, None, Shown);
            (1..=4).fold(comments, |comments, number| {
                comments
                    .with_vote(number, &ana())
                    .with_vote(number, &beto())
            })
        };
        let voted_for = |comments: &InMemoryComments| {
            let mut numbers: Vec<_> = comments.votes().iter().map(|vote| vote.0).collect();
            numbers.dedup();
            numbers
        };

        let by_its_member = voted();
        remove_as(&by_its_member, 1, &ana()).unwrap();
        assert_eq!(rows(&by_its_member)[0], (1, Placeholder));
        assert_eq!(voted_for(&by_its_member), [2, 3, 4]);
        remove_as(&by_its_member, 2, &beto()).unwrap();
        assert_eq!(voted_for(&by_its_member), [3, 4]);

        let by_a_maintainer = voted();
        let maintainer = Remover::Maintainer(REASON);
        block_on(remove_comment(&by_a_maintainer, 1, maintainer, NOW)).unwrap();
        assert_eq!(voted_for(&by_a_maintainer), [2, 3, 4]);

        let with_replies = voted();
        block_on(remove_comment_with_replies(&with_replies, 1, REASON, NOW)).unwrap();
        assert_eq!(voted_for(&with_replies), [4]);
    }

    #[test]
    fn removing_the_last_reply_of_a_comment_leaves_the_comment() {
        let comments = anas_comment().with_comment_by(&beto(), PROBLEM, Some(1), Shown);

        assert_eq!(remove_as(&comments, 2, &beto()), Ok(removed(0, false)));

        assert_eq!(rows(&comments), [(1, Shown)]);
    }

    #[test]
    fn someone_elses_comment_is_no_comment_to_a_member_even_under_their_own_or_by_nobody() {
        let comments = anas_comment_with_replies().with_comment(PROBLEM, None, Shown);

        // Beto's Reply is under Ana's Comment, and the last one is by nobody.
        for (number, member) in [(1, beto()), (2, ana()), (4, ana()), (9, ana())] {
            let removal = remove_as(&comments, number, &member);
            assert_eq!(removal, Err(RemoveCommentError::NoComment), "{number}");
        }

        assert_eq!(rows(&comments).len(), 4);
        assert_eq!(records(&comments), []);
    }

    #[test]
    fn a_member_removes_their_hidden_comment_and_one_under_a_hidden_post() {
        let hidden = PostNumber::solution(1);
        let comments = InMemoryComments::default()
            .with_post(PROBLEM)
            .with_hidden_post(hidden)
            .with_comment_by(&ana(), PROBLEM, None, Hidden)
            .with_comment_by(&ana(), hidden, None, Shown);

        for number in [1, 2] {
            assert_eq!(remove_as(&comments, number, &ana()), Ok(removed(0, false)));
        }

        assert_eq!(rows(&comments), []);
    }

    #[test]
    fn a_removal_sent_twice_changes_nothing_the_second_time() {
        for comments in [anas_comment(), anas_comment_with_replies()] {
            remove_as(&comments, 1, &ana()).unwrap();
            let rows_left = rows(&comments);

            let again = remove_as(&comments, 1, &ana());

            assert_eq!(again, Ok(CommentRemoved::AlreadyRemoved));
            assert_eq!(rows(&comments), rows_left);
            assert_eq!(records(&comments).len(), 1);
        }
    }

    #[test]
    fn a_maintainer_removes_any_comment_with_the_reason_and_leaves_its_replies() {
        let comments = anas_comment_with_replies().with_comment(PROBLEM, None, Shown);
        let maintainer = Remover::Maintainer(REASON);
        let remove = |number| block_on(remove_comment(&comments, number, maintainer, NOW));

        assert_eq!(remove(1), Ok(removed(0, true)));
        // By nobody.
        assert_eq!(remove(4), Ok(removed(0, false)));
        // A placeholder is no Comment to a maintainer either.
        assert_eq!(remove(1), Err(RemoveCommentError::NoComment));

        assert_eq!(rows(&comments), [(1, Placeholder), (2, Shown), (3, Shown)]);
        assert_eq!(
            records(&comments),
            [(1, Some(ana().id()), Some(REASON)), (4, None, Some(REASON))]
        );
    }

    #[test]
    fn a_maintainer_removes_a_comment_with_its_replies_and_leaves_no_placeholder() {
        let comments = anas_comment_with_replies().with_comment(PROBLEM, None, Shown);

        let removal = block_on(remove_comment_with_replies(&comments, 1, REASON, NOW));

        assert_eq!(removal, Ok(removed(2, false)));
        assert_eq!(rows(&comments), [(4, Shown)]);
        assert_eq!(
            records(&comments),
            [
                (1, Some(ana().id()), Some(REASON)),
                (2, Some(beto().id()), Some(REASON)),
                (3, Some(ana().id()), Some(REASON)),
            ]
        );
    }

    #[test]
    fn a_reply_removed_with_replies_goes_alone_and_takes_a_placeholder_left_with_none() {
        let comments = InMemoryComments::default()
            .with_post(PROBLEM)
            .with_comment(PROBLEM, None, Placeholder)
            .with_comment_by(&ana(), PROBLEM, Some(1), Shown)
            .with_comment_by(&beto(), PROBLEM, Some(1), Shown);
        let remove =
            |number| block_on(remove_comment_with_replies(&comments, number, REASON, NOW)).unwrap();

        assert_eq!(remove(2), removed(0, false));
        assert_eq!(rows(&comments), [(1, Placeholder), (3, Shown)]);
        assert_eq!(remove(3), removed(0, false));
        assert_eq!(rows(&comments), []);
    }

    #[test]
    fn a_member_who_left_the_site_and_a_storage_that_fails_remove_nothing() {
        let left = anas_comment().without_member(ana().id());
        assert_eq!(
            remove_as(&left, 1, &ana()),
            Err(RemoveCommentError::NoMember)
        );
        assert_eq!(rows(&left), [(1, Shown)]);

        let failing = anas_comment();
        failing.fail();
        assert_eq!(
            remove_as(&failing, 1, &ana()),
            Err(RemoveCommentError::Repository(RepositoryError))
        );
    }
}
