use time::OffsetDateTime;

use super::ports::{VoteRepository, VotedProblem, Voting};
use crate::members::Member;
use crate::members::application::{MemberRepository, RepositoryError, may_write};

/// A **Member** pressing the pill of a **Problem**, to cast a **Vote** or withdraw one.
#[derive(Debug, Clone, Copy)]
pub struct VoteRequest<'a> {
    /// The **Member** who votes, logged in.
    pub member: &'a Member,
    /// The version of the **Privacy notice** in force.
    pub consent_version: u32,
    /// The public number of the **Problem** (ADR 0018).
    pub number: i64,
}

/// Why a **Vote** was not cast or withdrawn. Nothing changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum VoteError {
    /// The **Member**'s consent is to an older **Privacy notice**, which they must accept
    /// again first (ADR 0014).
    #[error("the Member's consent is to an older Privacy notice")]
    ConsentNotCurrent,
    /// The **Member** is **Blocked** (ADR 0020).
    #[error("the Member is Blocked")]
    Blocked,
    /// No **Problem** anyone can see has the number, as when it is **Hidden**.
    #[error("no Problem anyone can see has the number")]
    NoProblem,
    /// The **Member** left the site while voting.
    #[error("the Member left the site")]
    NoMember,
    /// Storage failed.
    #[error(transparent)]
    Repository(#[from] RepositoryError),
}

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

/// Whether the **Member** of `request` may cast or withdraw a **Vote** at `now`: the checks
/// both use cases run before storage is asked anything about the **Problem**.
pub(super) async fn may_vote<M: MemberRepository>(
    members: &M,
    request: VoteRequest<'_>,
    now: OffsetDateTime,
) -> Result<(), VoteError> {
    let member = request.member;
    if !member.consent_is_current(request.consent_version) {
        return Err(VoteError::ConsentNotCurrent);
    }
    if !may_write(members, member.id(), now).await? {
        return Err(VoteError::Blocked);
    }
    Ok(())
}

/// What storage's answer means to the **Member**.
pub(super) fn answer(voting: Voting) -> Result<VotedProblem, VoteError> {
    match voting {
        Voting::Done(problem) => Ok(problem),
        Voting::NoProblem => Err(VoteError::NoProblem),
        Voting::NoMember => Err(VoteError::NoMember),
    }
}

#[cfg(test)]
pub(super) mod tests {
    #![allow(clippy::unwrap_used)]

    use pollster::block_on;

    use super::super::fakes::InMemoryProblems;
    use super::super::hide_problem::hide_problem;
    use super::super::post_problem::{PostingRequest, post_problem};
    use super::*;
    use crate::members::Block;
    use crate::members::application::fakes::{
        InMemoryMembers, InMemoryOperator, NOW, address, member,
    };
    use crate::problems::Hiding;
    use crate::reports::ReportReason;

    /// The version of the **Privacy notice** the fake Members consented to.
    pub const IN_FORCE: u32 = 1;
    pub const TITLE: &str = "No pharmacy opens at night in Guamani";

    pub fn ana() -> Member {
        member(1, "ana")
    }

    pub fn beto() -> Member {
        member(2, "beto")
    }

    pub fn site() -> InMemoryMembers {
        InMemoryMembers::default()
            .with_login(&address("ana"), &ana())
            .with_login(&address("beto"), &beto())
    }

    pub fn blocked_ana() -> InMemoryMembers {
        let block = Block::new(ReportReason::SpamOrAdvertising, None, NOW).unwrap();
        site().with_block(&address("ana"), block)
    }

    /// One **Problem**, numbered 1 and titled [`TITLE`], posted by Beto.
    pub fn betos_problem() -> InMemoryProblems {
        let problems = InMemoryProblems::default();
        let beto = beto();
        let posting = PostingRequest {
            member: &beto,
            consent_version: IN_FORCE,
            id: uuid::Uuid::from_u128(1),
            title: TITLE,
            description: "The nearest one is an hour away.",
            place: None,
        };
        let operator = InMemoryOperator::default();
        block_on(post_problem(&site(), &problems, &operator, posting, NOW)).unwrap();
        problems
    }

    /// Hides the **Problem** numbered 1.
    pub fn hide_the_first(problems: &InMemoryProblems) {
        let hiding = Hiding::new(ReportReason::SpamOrAdvertising, "", NOW);
        block_on(hide_problem(problems, 1, &hiding)).unwrap();
    }

    pub fn request(member: &Member, number: i64) -> VoteRequest<'_> {
        VoteRequest {
            member,
            consent_version: IN_FORCE,
            number,
        }
    }

    pub fn the_first() -> VotedProblem {
        VotedProblem {
            number: 1,
            title: TITLE.to_owned(),
        }
    }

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
