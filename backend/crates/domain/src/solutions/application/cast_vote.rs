use time::OffsetDateTime;

use super::ports::{NamedSolution, SolutionVoteRepository};
use crate::members::application::MemberRepository;
use crate::problems::application::{VoteError, VoteRequest, may_vote, voted_post};

/// A **Member** casts a **Vote** on a **Solution** at `now`, that it deserves to be used
/// (ADR 0027), and answers the **Solution**. The rules are those of a **Vote** on a **Problem**:
/// one who already holds one is answered the same and keeps it, there is no cap, and a
/// **Member** may vote for a **Solution** they posted. Whether they have used it is not asked.
///
/// The checks run in this order, and the first that fails answers: the Member's consent is to
/// the Privacy notice in force; they may write; then a **Solution** anyone can see has the
/// number, so a **Hidden** one is no Solution, even to its poster.
///
/// # Errors
///
/// [`VoteError`], naming the first check that failed, or that the Member left the site
/// meanwhile, or that storage failed.
pub async fn cast_vote<M: MemberRepository, V: SolutionVoteRepository>(
    members: &M,
    votes: &V,
    request: VoteRequest<'_>,
    now: OffsetDateTime,
) -> Result<NamedSolution, VoteError> {
    may_vote(members, request, now).await?;
    let voting = votes.cast(request.number, request.member.id(), now).await?;
    voted_post(voting)
}

#[cfg(test)]
mod tests {
    use pollster::block_on;

    use super::super::fakes::{InMemorySolutions, a_solution_by};
    use super::*;
    use crate::members::application::RepositoryError;
    use crate::members::application::fakes::{InMemoryMembers, NOW};
    use crate::problems::application::fakes::{IN_FORCE, ana, beto, blocked_ana, request, site};

    fn cast(
        members: &InMemoryMembers,
        solutions: &InMemorySolutions,
        request: VoteRequest<'_>,
    ) -> Result<NamedSolution, VoteError> {
        block_on(cast_vote(members, solutions, request, NOW))
    }

    /// Beto's **Solution**, numbered 1.
    fn betos_solution() -> InMemorySolutions {
        InMemorySolutions::default().with_solution(a_solution_by(beto().id(), NOW), 7)
    }

    fn the_first() -> NamedSolution {
        NamedSolution {
            number: 1,
            name: "Mapa".to_owned(),
        }
    }

    #[test]
    fn a_member_casts_one_vote_however_often_and_is_answered_the_solution() {
        let ana = ana();
        let solutions = betos_solution();

        let first = cast(&site(), &solutions, request(&ana, 1));
        let second = cast(&site(), &solutions, request(&ana, 1));

        assert_eq!((first, second), (Ok(the_first()), Ok(the_first())));
        assert_eq!(solutions.votes(), [(1, ana.id())]);
    }

    #[test]
    fn a_member_may_vote_for_a_solution_they_posted() {
        let beto = beto();
        let solutions = betos_solution();

        let cast = cast(&site(), &solutions, request(&beto, 1));

        assert_eq!(cast, Ok(the_first()));
        assert_eq!(solutions.votes(), [(1, beto.id())]);
    }

    #[test]
    fn a_blocked_member_casts_nothing_and_hears_about_the_consent_first() {
        let ana = ana();
        let solutions = betos_solution();
        let older = VoteRequest {
            consent_version: IN_FORCE + 1,
            ..request(&ana, 1)
        };

        let on_an_older_notice = cast(&blocked_ana(), &solutions, older);
        let blocked = cast(&blocked_ana(), &solutions, request(&ana, 1));
        let elsewhere = cast(&blocked_ana(), &solutions, request(&ana, 2));

        assert_eq!(on_an_older_notice, Err(VoteError::ConsentNotCurrent));
        assert_eq!(blocked, Err(VoteError::Blocked));
        assert_eq!(elsewhere, Err(VoteError::Blocked));
        assert_eq!(solutions.votes(), []);
    }

    #[test]
    fn a_hidden_solution_or_a_number_none_has_is_no_solution_even_to_its_poster() {
        let (ana, beto) = (ana(), beto());
        let solutions = betos_solution().all_hidden();

        let by_another = cast(&site(), &solutions, request(&ana, 1));
        let by_its_poster = cast(&site(), &solutions, request(&beto, 1));
        let of_no_solution = cast(&site(), &solutions, request(&ana, 2));

        assert_eq!(by_another, Err(VoteError::NoPost));
        assert_eq!(by_its_poster, Err(VoteError::NoPost));
        assert_eq!(of_no_solution, Err(VoteError::NoPost));
        assert_eq!(solutions.votes(), []);
    }

    #[test]
    fn a_member_who_left_the_site_meanwhile_casts_nothing() {
        let ana = ana();
        let solutions = betos_solution().without_member(ana.id());

        let cast = cast(&site(), &solutions, request(&ana, 1));

        assert_eq!(cast, Err(VoteError::NoMember));
        assert_eq!(solutions.votes(), []);
    }

    #[test]
    fn a_repository_that_fails_is_an_error() {
        let ana = ana();
        let solutions = betos_solution();
        solutions.fail();

        let cast = cast(&site(), &solutions, request(&ana, 1));

        assert_eq!(cast, Err(VoteError::Repository(RepositoryError)));
    }
}
