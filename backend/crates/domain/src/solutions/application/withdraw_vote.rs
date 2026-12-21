use time::OffsetDateTime;

use super::ports::{NamedSolution, SolutionVoteRepository};
use crate::members::application::MemberRepository;
use crate::problems::application::{VoteError, VoteRequest, may_vote, voted_post};

/// A **Member** withdraws their **Vote** on a **Solution** at `now`, and answers the
/// **Solution**. A **Member** who holds none is answered the same. Only the Member's own
/// **Vote** is ever withdrawn.
///
/// The checks run as [`cast_vote`](super::cast_vote) runs them, in the same order, so a
/// **Vote** on a **Hidden** **Solution** stays until it is shown again.
///
/// # Errors
///
/// [`VoteError`], naming the first check that failed, or that the Member left the site
/// meanwhile, or that storage failed.
pub async fn withdraw_vote<M: MemberRepository, V: SolutionVoteRepository>(
    members: &M,
    votes: &V,
    request: VoteRequest<'_>,
    now: OffsetDateTime,
) -> Result<NamedSolution, VoteError> {
    may_vote(members, request, now).await?;
    let voting = votes.withdraw(request.number, request.member.id()).await?;
    voted_post(voting)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use pollster::block_on;

    use super::super::cast_vote::cast_vote;
    use super::super::fakes::{InMemorySolutions, a_solution_by};
    use super::*;
    use crate::members::application::RepositoryError;
    use crate::members::application::fakes::{InMemoryMembers, NOW};
    use crate::problems::application::fakes::{IN_FORCE, ana, beto, blocked_ana, request, site};

    fn withdraw(
        members: &InMemoryMembers,
        solutions: &InMemorySolutions,
        request: VoteRequest<'_>,
    ) -> Result<NamedSolution, VoteError> {
        block_on(withdraw_vote(members, solutions, request, NOW))
    }

    /// Beto's **Solution**, with a **Vote** from Ana and one from Beto.
    fn voted_by_both() -> InMemorySolutions {
        let solutions =
            InMemorySolutions::default().with_solution(a_solution_by(beto().id(), NOW), 7);
        for member in [ana(), beto()] {
            block_on(cast_vote(&site(), &solutions, request(&member, 1), NOW)).unwrap();
        }
        solutions
    }

    #[test]
    fn a_member_withdraws_their_vote_alone_and_doing_it_again_is_a_success() {
        let (ana, beto) = (ana(), beto());
        let solutions = voted_by_both();
        let the_first = NamedSolution {
            number: 1,
            name: "Mapa".to_owned(),
        };

        let first = withdraw(&site(), &solutions, request(&ana, 1));
        let second = withdraw(&site(), &solutions, request(&ana, 1));

        assert_eq!((first, second), (Ok(the_first.clone()), Ok(the_first)));
        assert_eq!(solutions.votes(), [(1, beto.id())]);
    }

    #[test]
    fn a_blocked_member_keeps_their_vote_and_hears_about_the_consent_first() {
        let ana = ana();
        let solutions = voted_by_both();
        let older = VoteRequest {
            consent_version: IN_FORCE + 1,
            ..request(&ana, 1)
        };

        let on_an_older_notice = withdraw(&blocked_ana(), &solutions, older);
        let blocked = withdraw(&blocked_ana(), &solutions, request(&ana, 1));

        assert_eq!(on_an_older_notice, Err(VoteError::ConsentNotCurrent));
        assert_eq!(blocked, Err(VoteError::Blocked));
        assert_eq!(solutions.votes().len(), 2);
    }

    #[test]
    fn a_hidden_solution_is_no_solution_even_to_its_poster_and_keeps_its_votes() {
        let (ana, beto) = (ana(), beto());
        let solutions = voted_by_both().all_hidden();

        let by_another = withdraw(&site(), &solutions, request(&ana, 1));
        let by_its_poster = withdraw(&site(), &solutions, request(&beto, 1));

        assert_eq!(by_another, Err(VoteError::NoPost));
        assert_eq!(by_its_poster, Err(VoteError::NoPost));
        assert_eq!(solutions.votes().len(), 2);
    }

    #[test]
    fn a_member_who_left_the_site_meanwhile_is_no_member() {
        let ana = ana();
        let solutions = voted_by_both().without_member(ana.id());

        let withdrawn = withdraw(&site(), &solutions, request(&ana, 1));

        assert_eq!(withdrawn, Err(VoteError::NoMember));
    }

    #[test]
    fn a_repository_that_fails_is_an_error() {
        let ana = ana();
        let solutions = voted_by_both();
        solutions.fail();

        let withdrawn = withdraw(&site(), &solutions, request(&ana, 1));

        assert_eq!(withdrawn, Err(VoteError::Repository(RepositoryError)));
    }
}
