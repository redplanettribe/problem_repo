use time::OffsetDateTime;

use super::cast_vote::{VoteError, VoteRequest, answer, may_vote};
use super::ports::{VoteRepository, VotedProblem};
use crate::members::application::MemberRepository;

/// A **Member** withdraws their **Vote** on a **Problem** at `now` (spec #237), and answers the
/// **Problem**. A **Member** who holds none is answered the same. Only the Member's own
/// **Vote** is ever withdrawn.
///
/// The checks run as [`cast_vote`](super::cast_vote) runs them, in the same order: the
/// Member's consent is to the Privacy notice in force; they may write; then a **Problem**
/// anyone can see has the number, so a **Hidden** one is no Problem, even to its poster, and a
/// **Vote** on it stays until it is shown again.
///
/// # Errors
///
/// [`VoteError`], naming the first check that failed, or that the Member left the site
/// meanwhile, or that storage failed.
pub async fn withdraw_vote<M: MemberRepository, V: VoteRepository>(
    members: &M,
    votes: &V,
    request: VoteRequest<'_>,
    now: OffsetDateTime,
) -> Result<VotedProblem, VoteError> {
    may_vote(members, request, now).await?;
    let voting = votes.withdraw(request.number, request.member.id()).await?;
    answer(voting)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use pollster::block_on;

    use super::super::cast_vote::cast_vote;
    use super::super::cast_vote::tests::{
        IN_FORCE, ana, beto, betos_problem, blocked_ana, hide_the_first, request, site, the_first,
    };
    use super::super::fakes::InMemoryProblems;
    use super::*;
    use crate::members::application::RepositoryError;
    use crate::members::application::fakes::{InMemoryMembers, NOW};

    fn withdraw(
        members: &InMemoryMembers,
        problems: &InMemoryProblems,
        request: VoteRequest<'_>,
    ) -> Result<VotedProblem, VoteError> {
        block_on(withdraw_vote(members, problems, request, NOW))
    }

    /// Beto's **Problem**, with a **Vote** from Ana and one from Beto.
    fn voted_by_both() -> InMemoryProblems {
        let problems = betos_problem();
        for member in [ana(), beto()] {
            block_on(cast_vote(&site(), &problems, request(&member, 1), NOW)).unwrap();
        }
        problems
    }

    #[test]
    fn a_member_withdraws_their_vote_and_leaves_another_members() {
        let (ana, beto) = (ana(), beto());
        let problems = voted_by_both();

        let withdrawn = withdraw(&site(), &problems, request(&ana, 1));

        assert_eq!(withdrawn, Ok(the_first()));
        assert_eq!(problems.votes(), [(1, beto.id())]);
    }

    #[test]
    fn withdrawing_twice_leaves_none_and_is_a_success_each_time() {
        let ana = ana();
        let problems = betos_problem();
        block_on(cast_vote(&site(), &problems, request(&ana, 1), NOW)).unwrap();

        let first = withdraw(&site(), &problems, request(&ana, 1));
        let second = withdraw(&site(), &problems, request(&ana, 1));

        assert_eq!((first, second), (Ok(the_first()), Ok(the_first())));
        assert_eq!(problems.votes(), []);
    }

    #[test]
    fn a_blocked_member_on_an_older_privacy_notice_hears_about_the_consent() {
        let ana = ana();
        let problems = voted_by_both();
        let older = VoteRequest {
            consent_version: IN_FORCE + 1,
            ..request(&ana, 1)
        };

        let withdrawn = withdraw(&blocked_ana(), &problems, older);

        assert_eq!(withdrawn, Err(VoteError::ConsentNotCurrent));
        assert_eq!(problems.votes().len(), 2);
    }

    #[test]
    fn a_blocked_member_keeps_their_vote_and_hears_about_the_block() {
        let ana = ana();
        let problems = voted_by_both();

        let withdrawn = withdraw(&blocked_ana(), &problems, request(&ana, 1));
        let elsewhere = withdraw(&blocked_ana(), &problems, request(&ana, 2));

        assert_eq!(withdrawn, Err(VoteError::Blocked));
        assert_eq!(elsewhere, Err(VoteError::Blocked));
        assert_eq!(problems.votes().len(), 2);
    }

    #[test]
    fn a_hidden_problem_is_no_problem_even_to_its_poster_and_keeps_its_votes() {
        let (ana, beto) = (ana(), beto());
        let problems = voted_by_both();
        hide_the_first(&problems);

        let by_another = withdraw(&site(), &problems, request(&ana, 1));
        let by_its_poster = withdraw(&site(), &problems, request(&beto, 1));

        assert_eq!(by_another, Err(VoteError::NoProblem));
        assert_eq!(by_its_poster, Err(VoteError::NoProblem));
        assert_eq!(problems.votes().len(), 2);
    }

    #[test]
    fn a_member_who_left_the_site_meanwhile_is_no_member() {
        let ana = ana();
        let problems = betos_problem().without_member(ana.id());

        let withdrawn = withdraw(&site(), &problems, request(&ana, 1));

        assert_eq!(withdrawn, Err(VoteError::NoMember));
    }

    #[test]
    fn a_repository_that_fails_is_an_error() {
        let ana = ana();
        let problems = voted_by_both();
        problems.fail();

        let withdrawn = withdraw(&site(), &problems, request(&ana, 1));

        assert_eq!(withdrawn, Err(VoteError::Repository(RepositoryError)));
    }
}
