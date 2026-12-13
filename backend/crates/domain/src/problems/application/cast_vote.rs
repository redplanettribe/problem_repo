use time::OffsetDateTime;

use super::ports::{VoteRepository, VotedProblem};
use super::vote_request::{VoteError, VoteRequest, answer, may_vote};
use crate::members::application::MemberRepository;

/// A **Member** casts a **Vote** on a **Problem** at `now` (spec #237), and answers the
/// **Problem**. A **Member** who already holds one is answered the same, and keeps the one they
/// hold. A **Vote** has no cap of any kind, and a **Member** may vote for a **Problem** they
/// posted.
///
/// The checks run in this order, and the first that fails answers: the Member's consent is to
/// the Privacy notice in force; they may write, as [`may_write`] answers; then a **Problem**
/// anyone can see has the number, so a **Hidden** one is no Problem, even to its poster.
///
/// # Errors
///
/// [`VoteError`], naming the first check that failed, or that the Member left the site
/// meanwhile, or that storage failed.
pub async fn cast_vote<M: MemberRepository, V: VoteRepository>(
    members: &M,
    votes: &V,
    request: VoteRequest<'_>,
    now: OffsetDateTime,
) -> Result<VotedProblem, VoteError> {
    may_vote(members, request, now).await?;
    let voting = votes.cast(request.number, request.member.id(), now).await?;
    answer(voting)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use pollster::block_on;

    use super::super::fakes::{
        IN_FORCE, InMemoryProblems, ana, beto, betos_problem, blocked_ana, hide_the_first, request,
        site, the_first,
    };
    use super::*;
    use crate::members::application::RepositoryError;
    use crate::members::application::fakes::{InMemoryMembers, NOW};

    fn cast(
        members: &InMemoryMembers,
        problems: &InMemoryProblems,
        request: VoteRequest<'_>,
    ) -> Result<VotedProblem, VoteError> {
        block_on(cast_vote(members, problems, request, NOW))
    }

    #[test]
    fn a_member_casts_a_vote_and_is_answered_the_problem() {
        let ana = ana();
        let problems = betos_problem();

        let cast = cast(&site(), &problems, request(&ana, 1));

        assert_eq!(cast, Ok(the_first()));
        assert_eq!(problems.votes(), [(1, ana.id())]);
    }

    #[test]
    fn casting_twice_leaves_one_vote_and_is_a_success_each_time() {
        let ana = ana();
        let problems = betos_problem();

        let first = cast(&site(), &problems, request(&ana, 1));
        let second = cast(&site(), &problems, request(&ana, 1));

        assert_eq!((first, second), (Ok(the_first()), Ok(the_first())));
        assert_eq!(problems.votes(), [(1, ana.id())]);
    }

    #[test]
    fn a_member_may_vote_for_a_problem_they_posted() {
        let beto = beto();
        let problems = betos_problem();

        let cast = cast(&site(), &problems, request(&beto, 1));

        assert_eq!(cast, Ok(the_first()));
        assert_eq!(problems.votes(), [(1, beto.id())]);
    }

    #[test]
    fn a_blocked_member_on_an_older_privacy_notice_hears_about_the_consent() {
        let ana = ana();
        let problems = betos_problem();
        let older = VoteRequest {
            consent_version: IN_FORCE + 1,
            ..request(&ana, 1)
        };

        let cast = cast(&blocked_ana(), &problems, older);

        assert_eq!(cast, Err(VoteError::ConsentNotCurrent));
        assert_eq!(problems.votes(), []);
    }

    #[test]
    fn a_blocked_member_voting_for_a_problem_that_does_not_exist_hears_about_the_block() {
        let ana = ana();
        let problems = betos_problem();

        let cast = cast(&blocked_ana(), &problems, request(&ana, 2));

        assert_eq!(cast, Err(VoteError::Blocked));
    }

    #[test]
    fn a_blocked_member_casts_nothing() {
        let ana = ana();
        let problems = betos_problem();

        let cast = cast(&blocked_ana(), &problems, request(&ana, 1));

        assert_eq!(cast, Err(VoteError::Blocked));
        assert_eq!(problems.votes(), []);
    }

    #[test]
    fn a_number_no_problem_has_is_no_problem() {
        let ana = ana();
        let problems = betos_problem();

        let cast = cast(&site(), &problems, request(&ana, 2));

        assert_eq!(cast, Err(VoteError::NoProblem));
        assert_eq!(problems.votes(), []);
    }

    #[test]
    fn a_hidden_problem_is_no_problem_even_to_its_poster() {
        let (ana, beto) = (ana(), beto());
        let problems = betos_problem();
        hide_the_first(&problems);

        let by_another = cast(&site(), &problems, request(&ana, 1));
        let by_its_poster = cast(&site(), &problems, request(&beto, 1));

        assert_eq!(by_another, Err(VoteError::NoProblem));
        assert_eq!(by_its_poster, Err(VoteError::NoProblem));
        assert_eq!(problems.votes(), []);
    }

    #[test]
    fn a_member_who_left_the_site_meanwhile_casts_nothing() {
        let ana = ana();
        let problems = betos_problem().without_member(ana.id());

        let cast = cast(&site(), &problems, request(&ana, 1));

        assert_eq!(cast, Err(VoteError::NoMember));
        assert_eq!(problems.votes(), []);
    }

    #[test]
    fn a_repository_that_fails_is_an_error() {
        let ana = ana();
        let problems = betos_problem();
        problems.fail();

        let cast = cast(&site(), &problems, request(&ana, 1));

        assert_eq!(cast, Err(VoteError::Repository(RepositoryError)));
    }

    #[test]
    fn a_member_repository_that_fails_is_an_error_and_casts_nothing() {
        let ana = ana();
        let members = site();
        members.fail();
        let problems = betos_problem();

        let cast = cast(&members, &problems, request(&ana, 1));

        assert_eq!(cast, Err(VoteError::Repository(RepositoryError)));
        assert_eq!(problems.votes(), []);
    }
}
