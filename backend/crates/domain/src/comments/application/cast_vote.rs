use time::OffsetDateTime;

use super::ports::CommentVoteRepository;
use crate::members::application::MemberRepository;
use crate::problems::application::{VoteError, VoteRequest, may_vote, voted};

/// A **Member** casts a **Vote** on a **Comment** at `now`, a **Reply** or not: that it deserves to
/// be read (ADR 0027). The rules are those of a **Vote** on a **Post**: one who already holds one is
/// answered the same and keeps it, there is no cap, and a **Member** may vote for a **Comment** they
/// posted. Writing one casts nothing.
///
/// The checks run in this order, and the first that fails answers: the **Member's** consent is to
/// the **Privacy notice** in force; they may write; then a **Comment** anyone can read has the
/// number, as [`CommentVoteRepository`] says, so a **Hidden** one is no **Comment**, even to the
/// **Member** it is posted by.
///
/// # Errors
///
/// [`VoteError`], naming the first check that failed, or that the **Member** left the site
/// meanwhile, or that storage failed.
pub async fn cast_vote<M: MemberRepository, V: CommentVoteRepository>(
    members: &M,
    votes: &V,
    request: VoteRequest<'_>,
    now: OffsetDateTime,
) -> Result<(), VoteError> {
    may_vote(members, request, now).await?;
    let voting = votes.cast(request.number, request.member.id(), now).await?;
    voted(voting)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use pollster::block_on;

    use super::super::fakes::InMemoryComments;
    use super::*;
    use crate::comments::CommentState::{Hidden, Placeholder, Shown};
    use crate::members::application::RepositoryError;
    use crate::members::application::fakes::{InMemoryMembers, NOW};
    use crate::problems::PostNumber;
    use crate::problems::application::fakes::{IN_FORCE, ana, beto, blocked_ana, request, site};

    const PROBLEM: PostNumber = PostNumber::problem(1);
    const SOLUTION: PostNumber = PostNumber::solution(1);

    fn cast(
        members: &InMemoryMembers,
        comments: &InMemoryComments,
        request: VoteRequest<'_>,
    ) -> Result<(), VoteError> {
        block_on(cast_vote(members, comments, request, NOW))
    }

    /// Beto's **Comment**, numbered 1, under a **Problem**.
    fn betos_comment() -> InMemoryComments {
        InMemoryComments::default()
            .with_post(PROBLEM)
            .with_comment_by(&beto(), PROBLEM, None, Shown)
    }

    #[test]
    fn a_member_casts_one_vote_however_often() {
        let ana = ana();
        let comments = betos_comment();

        let first = cast(&site(), &comments, request(&ana, 1));
        let second = cast(&site(), &comments, request(&ana, 1));

        assert_eq!((first, second), (Ok(()), Ok(())));
        assert_eq!(comments.votes(), [(1, ana.id())]);
    }

    #[test]
    fn a_comment_starts_with_no_votes_and_its_member_may_cast_one() {
        let beto = beto();
        let comments = betos_comment();
        assert_eq!(comments.votes(), []);

        let cast = cast(&site(), &comments, request(&beto, 1));

        assert_eq!(cast, Ok(()));
        assert_eq!(comments.votes(), [(1, beto.id())]);
    }

    #[test]
    fn a_reply_takes_one_under_the_line_of_a_hidden_comment_or_a_placeholder_too() {
        let ana = ana();
        for above in [Shown, Hidden, Placeholder] {
            let comments = InMemoryComments::default()
                .with_post(SOLUTION)
                .with_comment(SOLUTION, None, above)
                .with_comment(SOLUTION, Some(1), Shown);

            let cast = cast(&site(), &comments, request(&ana, 2));

            assert_eq!(cast, Ok(()), "under one {above:?}");
            assert_eq!(comments.votes(), [(2, ana.id())]);
        }
    }

    #[test]
    fn a_blocked_member_casts_nothing_and_hears_about_the_consent_first() {
        let ana = ana();
        let comments = betos_comment();
        let older = VoteRequest {
            consent_version: IN_FORCE + 1,
            ..request(&ana, 1)
        };

        let on_an_older_notice = cast(&blocked_ana(), &comments, older);
        let blocked = cast(&blocked_ana(), &comments, request(&ana, 1));
        let elsewhere = cast(&blocked_ana(), &comments, request(&ana, 2));

        assert_eq!(on_an_older_notice, Err(VoteError::ConsentNotCurrent));
        assert_eq!(blocked, Err(VoteError::Blocked));
        assert_eq!(elsewhere, Err(VoteError::Blocked));
        assert_eq!(comments.votes(), []);
    }

    #[test]
    fn a_hidden_comment_is_none_even_to_its_member() {
        let (ana, beto) = (ana(), beto());
        let comments = betos_comment();
        comments.hide(1);

        let by_another = cast(&site(), &comments, request(&ana, 1));
        let by_its_member = cast(&site(), &comments, request(&beto, 1));

        assert_eq!(by_another, Err(VoteError::NotFound));
        assert_eq!(by_its_member, Err(VoteError::NotFound));
        assert_eq!(comments.votes(), []);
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
            let cast = cast(&site(), &comments, request(&ana, number));

            assert_eq!(cast, Err(VoteError::NotFound), "the number {number}");
        }
        assert_eq!(comments.votes(), []);
    }

    #[test]
    fn a_member_who_left_the_site_meanwhile_casts_nothing() {
        let ana = ana();
        let comments = betos_comment().without_member(ana.id());

        let cast = cast(&site(), &comments, request(&ana, 1));

        assert_eq!(cast, Err(VoteError::NoMember));
        assert_eq!(comments.votes(), []);
    }

    #[test]
    fn a_repository_that_fails_is_an_error() {
        let ana = ana();
        let comments = betos_comment();
        comments.fail();

        let cast = cast(&site(), &comments, request(&ana, 1));

        assert_eq!(cast, Err(VoteError::Repository(RepositoryError)));
    }
}
