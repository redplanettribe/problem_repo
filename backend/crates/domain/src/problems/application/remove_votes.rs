use time::OffsetDateTime;

use super::ports::{RemovedVotes, VoteRepository};
use crate::members::MemberId;
use crate::members::application::{MemberRepository, RepositoryError, may_write};

/// Why a **Member's** **Votes** were not removed. Nothing changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum RemoveVotesError {
    /// The **Member** may write, so they are not **Blocked** now, as when their block has
    /// lapsed and the cleanup has not lifted it yet. A maintainer blocks first, then removes.
    #[error("the Member may write, so is not Blocked now")]
    MayWrite,
    /// Storage failed.
    #[error(transparent)]
    Repository(#[from] RepositoryError),
}

/// A maintainer removes every **Vote** of the **Member** `member_id`, on every **Problem**, every
/// **Solution** and every **Comment**, **Hidden** ones included, in one step, for when the Votes
/// themselves were the abuse (specs #237, #402 and #516). Answers how many were removed on each, 0
/// when they held none.
///
/// It refuses a Member who may write, as [`may_write`] answers at `now`: the removal is for a
/// **Blocked** Member only, so a mistyped **Username** cannot erase an honest Member's Votes.
///
/// # Errors
///
/// [`RemoveVotesError`]: the Member may write, or storage failed. Then no Vote is removed.
pub async fn remove_votes<M: MemberRepository, V: VoteRepository>(
    members: &M,
    votes: &V,
    member_id: MemberId,
    now: OffsetDateTime,
) -> Result<RemovedVotes, RemoveVotesError> {
    if may_write(members, member_id, now).await? {
        return Err(RemoveVotesError::MayWrite);
    }
    Ok(votes.remove_every_vote_of(member_id).await?)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use pollster::block_on;
    use time::Duration;

    use super::super::fakes::{InMemoryProblems, ana, beto, blocked_ana, site};
    use super::*;
    use crate::members::Block;
    use crate::members::application::fakes::{InMemoryMembers, NOW, address};
    use crate::reports::ReportReason;

    /// Ana's **Votes** on three **Problems**, a **Solution** and two **Comments**, and Beto's on two
    /// of those Problems, that Solution and one of those Comments.
    fn votes() -> InMemoryProblems {
        let (ana, beto) = (ana().id(), beto().id());
        InMemoryProblems::default()
            .with_vote(1, ana)
            .with_vote(1, beto)
            .with_vote(2, ana)
            .with_vote(3, ana)
            .with_vote(3, beto)
            .with_vote_on_solution(1, ana)
            .with_vote_on_solution(1, beto)
            .with_vote_on_comment(1, ana)
            .with_vote_on_comment(2, ana)
            .with_vote_on_comment(2, beto)
    }

    fn remove(
        members: &InMemoryMembers,
        votes: &InMemoryProblems,
    ) -> Result<RemovedVotes, RemoveVotesError> {
        block_on(remove_votes(members, votes, ana().id(), NOW))
    }

    #[test]
    fn every_vote_of_a_blocked_member_on_any_kind_is_removed_and_nobody_elses() {
        let votes = votes();

        let removed = remove(&blocked_ana(), &votes);

        assert_eq!(
            removed,
            Ok(RemovedVotes {
                on_problems: 3,
                on_solutions: 1,
                on_comments: 2,
            })
        );
        assert_eq!(votes.votes(), [(1, beto().id()), (3, beto().id())]);
        assert_eq!(votes.votes_on_solutions(), [(1, beto().id())]);
        assert_eq!(votes.votes_on_comments(), [(2, beto().id())]);
    }

    #[test]
    fn a_blocked_member_with_no_votes_has_none_removed() {
        let votes = InMemoryProblems::default().with_vote(1, beto().id());

        let removed = remove(&blocked_ana(), &votes);

        assert_eq!(
            removed,
            Ok(RemovedVotes {
                on_problems: 0,
                on_solutions: 0,
                on_comments: 0,
            })
        );
        assert_eq!(votes.votes(), [(1, beto().id())]);
    }

    #[test]
    fn a_member_who_may_write_is_refused_and_keeps_their_votes() {
        let votes = votes();

        let removed = remove(&site(), &votes);

        assert_eq!(removed, Err(RemoveVotesError::MayWrite));
        assert_eq!(votes.votes().len(), 5);
        assert_eq!(votes.votes_on_solutions().len(), 2);
        assert_eq!(votes.votes_on_comments().len(), 3);
    }

    #[test]
    fn a_member_whose_block_has_lapsed_but_is_not_yet_lifted_is_refused() {
        let lapsed = Block::new(
            ReportReason::SpamOrAdvertising,
            Some(NOW - Duration::hours(1)),
            NOW - Duration::days(30),
        )
        .unwrap();
        let members = site().with_block(&address("ana"), lapsed);
        let votes = votes();

        let removed = remove(&members, &votes);

        assert_eq!(removed, Err(RemoveVotesError::MayWrite));
        assert_eq!(votes.votes().len(), 5);
        assert_eq!(votes.votes_on_solutions().len(), 2);
        assert_eq!(votes.votes_on_comments().len(), 3);
    }

    #[test]
    fn a_member_repository_that_fails_is_an_error_and_removes_nothing() {
        let members = blocked_ana();
        members.fail();
        let votes = votes();

        let removed = remove(&members, &votes);

        assert_eq!(removed, Err(RemoveVotesError::Repository(RepositoryError)));
        assert_eq!(votes.votes().len(), 5);
        assert_eq!(votes.votes_on_solutions().len(), 2);
        assert_eq!(votes.votes_on_comments().len(), 3);
    }

    #[test]
    fn a_vote_repository_that_fails_is_an_error() {
        let votes = votes();
        votes.fail();

        let removed = remove(&blocked_ana(), &votes);

        assert_eq!(removed, Err(RemoveVotesError::Repository(RepositoryError)));
    }
}
