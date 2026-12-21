use time::OffsetDateTime;

use super::ports::ProblemRepository;
use crate::members::Member;
use crate::members::application::{MemberRepository, RepositoryError, may_write};
use crate::problems::{CapReached, PostingCaps};

/// Whether a **Member** may post a **Problem** now, as the form at `/publicar` asks before it
/// is written (spec #202).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PostingState {
    /// One more **Problem** of theirs fits.
    Open,
    /// The **Member** is **Blocked** (ADR 0020).
    Blocked,
    /// A cap of the whole site or of the **Member** is reached, and the wait until one more
    /// fits (ADR 0019).
    CapReached(CapReached),
}

/// Whether the **Member** `member` may post a **Problem** at `now`, so the form tells them
/// before they write rather than after.
///
/// It answers what [`post_problem`](super::post_problem) would, from the same checks in the
/// same order, leaving out those that need what is typed: a Member who may not write, as
/// [`may_write`] answers, is [`PostingState::Blocked`]; then the caps of
/// [`PostingCaps::POSTS`] judge one more post, the site-wide ones before the Member's. The
/// consent check is left to the page, which sends a Member on an older **Privacy notice** to
/// accept it first. A **Problem** posted by someone else meanwhile may still close posting
/// before the Member sends theirs, so the check of the post stays the backstop.
///
/// # Errors
///
/// [`RepositoryError`] when storage failed.
pub async fn posting_state<M: MemberRepository, P: ProblemRepository>(
    members: &M,
    problems: &P,
    member: &Member,
    now: OffsetDateTime,
) -> Result<PostingState, RepositoryError> {
    if !may_write(members, member.id(), now).await? {
        return Ok(PostingState::Blocked);
    }
    let caps = PostingCaps::POSTS.in_force(member.consented_at(), now);
    let counted = problems
        .counted_posts(member.id(), caps.counted_after())
        .await?;
    Ok(match caps.judge(counted.stored()) {
        Ok(_) => PostingState::Open,
        Err(reached) => PostingState::CapReached(reached),
    })
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use pollster::block_on;
    use time::Duration;
    use uuid::Uuid;

    use super::super::fakes::InMemoryProblems;
    use super::super::post_problem::{PostingRequest, post_problem};
    use super::super::remove_problem::remove_problem;
    use super::*;
    use crate::images::application::fakes::InMemoryStore;
    use crate::members::Block;
    use crate::members::application::fakes::{
        InMemoryMembers, InMemoryOperator, NOW, address, member,
    };
    use crate::problems::{Remover, Wait};
    use crate::reports::ReportReason;

    fn ana() -> Member {
        member(1, "ana")
    }

    fn site() -> InMemoryMembers {
        InMemoryMembers::default().with_login(&address("ana"), &ana())
    }

    /// A moment past Ana's first day, which started at [`NOW`].
    fn settled() -> OffsetDateTime {
        NOW + Duration::days(2)
    }

    /// `member` posts a **Problem** titled after `seed` at `at`, which must be stored.
    fn posted(
        members: &InMemoryMembers,
        problems: &InMemoryProblems,
        member: &Member,
        seed: u128,
        at: OffsetDateTime,
    ) {
        let title = format!("Problem {seed}");
        let request = PostingRequest {
            member,
            consent_version: 1,
            id: Uuid::from_u128(seed),
            title: &title,
            description: "What happens.",
            place: None,
            categories: &["salud"],
            tags: "",
        };
        let operator = InMemoryOperator::default();
        block_on(post_problem(
            members, problems, problems, &operator, request, at,
        ))
        .unwrap();
    }

    fn state_of_ana(
        members: &InMemoryMembers,
        problems: &InMemoryProblems,
        now: OffsetDateTime,
    ) -> PostingState {
        block_on(posting_state(members, problems, &ana(), now)).unwrap()
    }

    /// `count` other **Members** post a **Problem** each, one a second, the last at `last`.
    fn others_post(problems: &InMemoryProblems, count: u32, last: OffsetDateTime) {
        let members = InMemoryMembers::default();
        for n in 0..count {
            let other = member(100 + u128::from(n), &format!("vecina{n}"));
            let at = last - Duration::seconds(i64::from(count - 1 - n));
            posted(&members, problems, &other, 100 + u128::from(n), at);
        }
    }

    #[test]
    fn a_member_with_nothing_posted_may_post() {
        let state = state_of_ana(&site(), &InMemoryProblems::default(), NOW);

        assert_eq!(state, PostingState::Open);
    }

    #[test]
    fn a_blocked_member_is_told_so() {
        let block = Block::new(ReportReason::SpamOrAdvertising, None, NOW).unwrap();
        let members = site().with_block(&address("ana"), block);

        let state = state_of_ana(&members, &InMemoryProblems::default(), NOW);

        assert_eq!(state, PostingState::Blocked);
    }

    #[test]
    fn a_member_whose_block_lapsed_may_post() {
        let block = Block::new(ReportReason::Other, Some(NOW + Duration::days(1)), NOW).unwrap();
        let members = site().with_block(&address("ana"), block);

        let state = state_of_ana(
            &members,
            &InMemoryProblems::default(),
            NOW + Duration::days(1),
        );

        assert_eq!(state, PostingState::Open);
    }

    #[test]
    fn a_member_who_just_posted_waits_a_minute() {
        let (members, problems) = (site(), InMemoryProblems::default());
        posted(&members, &problems, &ana(), 1, settled());

        let state = state_of_ana(&members, &problems, settled() + Duration::seconds(20));

        assert_eq!(
            state,
            PostingState::CapReached(CapReached::PerMinute(Wait::Minutes(1)))
        );
    }

    #[test]
    fn a_member_who_posted_two_on_their_first_day_waits_for_it_to_end() {
        let (members, problems) = (site(), InMemoryProblems::default());
        posted(&members, &problems, &ana(), 1, NOW + Duration::hours(1));
        posted(&members, &problems, &ana(), 2, NOW + Duration::hours(2));

        let state = state_of_ana(&members, &problems, NOW + Duration::hours(3));

        // The first day ends 21 hours later, and the daily cap after it has room.
        assert_eq!(
            state,
            PostingState::CapReached(CapReached::FirstDay(Wait::Hours(21)))
        );
    }

    #[test]
    fn a_member_who_posted_five_in_a_day_waits_for_the_oldest_to_leave_it() {
        let (members, problems) = (site(), InMemoryProblems::default());
        for n in 0..5 {
            posted(
                &members,
                &problems,
                &ana(),
                n,
                settled() + Duration::hours(i64::try_from(n).unwrap()),
            );
        }

        let state = state_of_ana(&members, &problems, settled() + Duration::hours(5));

        assert_eq!(
            state,
            PostingState::CapReached(CapReached::PerDay(Wait::Hours(19)))
        );
    }

    #[test]
    fn posting_closed_for_everyone_wins_over_the_members_own_cap() {
        let (members, problems) = (site(), InMemoryProblems::default());
        posted(&members, &problems, &ana(), 1, settled());
        // With Ana's, the site took 60 this hour.
        others_post(&problems, 59, settled() + Duration::seconds(10));

        let state = state_of_ana(&members, &problems, settled() + Duration::seconds(20));

        // Ana's minute frees in 40 seconds, but the site's hour waits for its oldest post.
        assert!(
            matches!(state, PostingState::CapReached(CapReached::SiteWide(_))),
            "{state:?}"
        );
    }

    #[test]
    fn problems_removed_across_the_site_still_close_posting_for_everyone() {
        let (members, problems) = (site(), InMemoryProblems::default());
        others_post(&problems, 60, settled());
        let maintainer = Remover::Maintainer(ReportReason::SpamOrAdvertising);
        for number in 1..=60 {
            block_on(remove_problem(
                &problems,
                &InMemoryStore::default(),
                number,
                maintainer,
                settled(),
            ))
            .unwrap();
        }

        let state = state_of_ana(&members, &problems, settled() + Duration::seconds(20));

        assert!(
            matches!(state, PostingState::CapReached(CapReached::SiteWide(_))),
            "{state:?}"
        );
    }

    #[test]
    fn a_blocked_member_is_told_of_the_block_even_when_posting_is_closed_for_everyone() {
        let block = Block::new(ReportReason::Other, None, NOW).unwrap();
        let members = site().with_block(&address("ana"), block);
        let problems = InMemoryProblems::default();
        others_post(&problems, 60, settled());

        let state = state_of_ana(&members, &problems, settled());

        // The post would be refused as Blocked first, and waiting would not help.
        assert_eq!(state, PostingState::Blocked);
    }

    #[test]
    fn a_failed_read_is_a_repository_error() {
        let problems = InMemoryProblems::default();
        problems.fail();

        let state = block_on(posting_state(&site(), &problems, &ana(), NOW));

        assert_eq!(state, Err(RepositoryError));
    }
}
