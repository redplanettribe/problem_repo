use time::OffsetDateTime;

use super::ports::CommentVoteRepository;
use crate::members::application::MemberRepository;
use crate::problems::application::{VoteError, VoteRequest, may_vote, voted};

/// A **Member** withdraws their **Vote** on a **Comment** at `now`. One who holds none is answered
/// the same. Only the **Member's** own **Vote** is ever withdrawn.
///
/// The checks run as [`cast_vote`](super::cast_vote) runs them, in the same order, so a **Vote** on
/// a **Hidden** **Comment**, or under a **Hidden** **Post**, stays until it is shown again.
///
/// # Errors
///
/// [`VoteError`], naming the first check that failed, or that the **Member** left the site
/// meanwhile, or that storage failed.
pub async fn withdraw_vote<M: MemberRepository, V: CommentVoteRepository>(
    members: &M,
    votes: &V,
    request: VoteRequest<'_>,
    now: OffsetDateTime,
) -> Result<(), VoteError> {
    may_vote(members, request, now).await?;
    let voting = votes.withdraw(request.number, request.member.id()).await?;
    voted(voting)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use pollster::block_on;

    use super::super::cast_vote::cast_vote;
    use super::super::fakes::InMemoryComments;
    use super::*;
    use crate::comments::CommentState::{Placeholder, Shown};
    use crate::members::application::RepositoryError;
    use crate::members::application::fakes::{InMemoryMembers, NOW};
    use crate::problems::PostNumber;
    use crate::problems::application::fakes::{IN_FORCE, ana, beto, blocked_ana, request, site};

    const PROBLEM: PostNumber = PostNumber::problem(1);
    const SOLUTION: PostNumber = PostNumber::solution(1);

    fn withdraw(
        members: &InMemoryMembers,
        comments: &InMemoryComments,
        request: VoteRequest<'_>,
    ) -> Result<(), VoteError> {
        block_on(withdraw_vote(members, comments, request, NOW))
    }

    /// Beto's **Comment**, numbered 1, with a **Vote** from Ana and one from Beto.
    fn voted_by_both() -> InMemoryComments {
        let comments = InMemoryComments::default()
            .with_post(PROBLEM)
            .with_comment_by(&beto(), PROBLEM, None, Shown);
        for member in [ana(), beto()] {
            block_on(cast_vote(&site(), &comments, request(&member, 1), NOW)).unwrap();
        }
        comments
    }

    #[test]
    fn a_member_withdraws_their_vote_alone_and_doing_it_again_is_a_success() {
        let (ana, beto) = (ana(), beto());
        let comments = voted_by_both();

        let first = withdraw(&site(), &comments, request(&ana, 1));
        let second = withdraw(&site(), &comments, request(&ana, 1));

        assert_eq!((first, second), (Ok(()), Ok(())));
        assert_eq!(comments.votes(), [(1, beto.id())]);
    }

    #[test]
    fn a_blocked_member_keeps_their_vote_and_hears_about_the_consent_first() {
        let ana = ana();
        let comments = voted_by_both();
        let older = VoteRequest {
            consent_version: IN_FORCE + 1,
            ..request(&ana, 1)
        };

        let on_an_older_notice = withdraw(&blocked_ana(), &comments, older);
        let blocked = withdraw(&blocked_ana(), &comments, request(&ana, 1));
        let elsewhere = withdraw(&blocked_ana(), &comments, request(&ana, 2));

        assert_eq!(on_an_older_notice, Err(VoteError::ConsentNotCurrent));
        assert_eq!(blocked, Err(VoteError::Blocked));
        assert_eq!(elsewhere, Err(VoteError::Blocked));
        assert_eq!(comments.votes().len(), 2);
    }

    #[test]
    fn a_hidden_comment_is_none_even_to_its_member_and_keeps_its_votes() {
        let (ana, beto) = (ana(), beto());
        let comments = voted_by_both();
        comments.hide(1);

        let by_another = withdraw(&site(), &comments, request(&ana, 1));
        let by_its_member = withdraw(&site(), &comments, request(&beto, 1));

        assert_eq!(by_another, Err(VoteError::NotFound));
        assert_eq!(by_its_member, Err(VoteError::NotFound));
        assert_eq!(comments.votes().len(), 2);
    }

    #[test]
    fn one_under_a_hidden_post_a_placeholder_and_a_number_none_has_are_no_comment() {
        let ana = ana();
        let comments = InMemoryComments::default()
            .with_post(PROBLEM)
            .with_hidden_post(SOLUTION)
            .with_comment(SOLUTION, None, Shown)
            .with_comment(PROBLEM, None, Placeholder);

        for number in [1, 2, 3] {
            let withdrawn = withdraw(&site(), &comments, request(&ana, number));

            assert_eq!(withdrawn, Err(VoteError::NotFound), "the number {number}");
        }
    }

    #[test]
    fn a_member_who_left_the_site_meanwhile_is_no_member() {
        let ana = ana();
        let comments = voted_by_both().without_member(ana.id());

        let withdrawn = withdraw(&site(), &comments, request(&ana, 1));

        assert_eq!(withdrawn, Err(VoteError::NoMember));
    }

    #[test]
    fn a_repository_that_fails_is_an_error() {
        let ana = ana();
        let comments = voted_by_both();
        comments.fail();

        let withdrawn = withdraw(&site(), &comments, request(&ana, 1));

        assert_eq!(withdrawn, Err(VoteError::Repository(RepositoryError)));
    }
}
