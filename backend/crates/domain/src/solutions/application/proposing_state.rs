use time::OffsetDateTime;

use super::caps::{one_more_post_fits, one_more_statement_fits};
use super::ports::{RepositoryCheckRepository, SolutionRepository};
use crate::members::Member;
use crate::members::application::{MemberRepository, RepositoryError, may_write};
use crate::problems::{CapReached, StoredPosts, Wait};
use crate::solutions::REPOSITORY_CHECK_CAPS;

/// Whether a **Member** may propose a **Solution** now, as the block on a **Problem's** page
/// asks before they give the address of its **Repository**.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProposingState {
    /// They may give an address.
    Open,
    /// The **Member** is **Blocked** (ADR 0020).
    Blocked,
    /// They used up their checks of **Repositories**, and the wait until one more fits.
    ChecksUsedUp(Wait),
    /// They can neither post a **Solution** nor say that one addresses a **Problem**, and this
    /// cap is the one of the two that opens first.
    NothingFits(ProposingCap),
}

/// A cap that stops a **Member** from one of the two things proposing a **Repository** may store.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProposingCap {
    /// On posting a **Solution**.
    OnPosts(CapReached),
    /// On saying that a **Solution** addresses a **Problem**.
    OnStatements(CapReached),
}

/// Whether the **Member** `member` may propose a **Solution** at `now`, so the block tells them
/// before they give an address rather than after.
///
/// It answers what [`check_repository`](super::check_repository) would, from the same checks in
/// the same order, leaving out those that need the address: a Member who may not write, as
/// [`may_write`] answers, is [`ProposingState::Blocked`]; then [`REPOSITORY_CHECK_CAPS`] judge
/// one more check; then the caps on posting a **Solution** and on saying that one addresses a
/// **Problem**. Only both reached close the block, until the first of them opens: which of the
/// two the **Repository** needs, the site cannot know before it has the address. The consent
/// check is left to the page, as for the form that posts a **Problem**.
///
/// # Errors
///
/// [`RepositoryError`] when storage failed.
pub async fn proposing_state<M, C, S>(
    members: &M,
    checks: &C,
    solutions: &S,
    member: &Member,
    now: OffsetDateTime,
) -> Result<ProposingState, RepositoryError>
where
    M: MemberRepository,
    C: RepositoryCheckRepository,
    S: SolutionRepository,
{
    if !may_write(members, member.id(), now).await? {
        return Ok(ProposingState::Blocked);
    }
    let caps = REPOSITORY_CHECK_CAPS.in_force(member.consented_at(), now);
    let by_the_member = checks
        .counted_checks(member.id(), caps.counted_after())
        .await?;
    // No cap on checks reads what the whole site asked for.
    let judged = caps.judge(StoredPosts {
        across_the_site: &[],
        by_the_member: &by_the_member,
    });
    if let Err(reached) = judged {
        return Ok(ProposingState::ChecksUsedUp(reached.wait()));
    }
    let Err(on_posts) = one_more_post_fits(solutions, member, now).await? else {
        return Ok(ProposingState::Open);
    };
    let Err(on_statements) = one_more_statement_fits(solutions, member, now).await? else {
        return Ok(ProposingState::Open);
    };
    let opens_first = if on_statements.wait() < on_posts.wait() {
        ProposingCap::OnStatements(on_statements)
    } else {
        ProposingCap::OnPosts(on_posts)
    };
    Ok(ProposingState::NothingFits(opens_first))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use pollster::block_on;
    use time::Duration;

    use super::super::fakes::{InMemoryChecks, InMemorySolutions};
    use super::*;
    use crate::members::Block;
    use crate::members::application::fakes::{InMemoryMembers, NOW, address, member};
    use crate::reports::ReportReason;

    fn ana() -> Member {
        member(1, "ana")
    }

    fn site() -> InMemoryMembers {
        InMemoryMembers::default().with_login(&address("ana"), &ana())
    }

    fn state(members: &InMemoryMembers, checks: &InMemoryChecks) -> ProposingState {
        state_beside(members, checks, &InMemorySolutions::default())
    }

    /// The same, beside the **Solutions** posted and the statements made.
    fn state_beside(
        members: &InMemoryMembers,
        checks: &InMemoryChecks,
        solutions: &InMemorySolutions,
    ) -> ProposingState {
        block_on(proposing_state(members, checks, solutions, &ana(), NOW)).unwrap()
    }

    /// `count` checks by the **Member** `id`, the oldest 20 hours ago.
    fn checks_by(id: u128, count: usize) -> InMemoryChecks {
        let oldest = NOW - Duration::hours(20);
        let later = std::iter::repeat_n(NOW - Duration::hours(1), count - 1);
        InMemoryChecks::default().with_checks_at(
            member(id, "quien").id(),
            std::iter::once(oldest).chain(later),
        )
    }

    #[test]
    fn it_is_open_to_a_member_with_a_check_left_whatever_others_asked_for() {
        for checks in [
            InMemoryChecks::default(),
            checks_by(1, 19),
            checks_by(2, 20),
        ] {
            assert_eq!(state(&site(), &checks), ProposingState::Open);
        }
    }

    #[test]
    fn it_is_closed_to_a_member_who_used_up_their_checks_until_the_oldest_leaves_the_day() {
        assert_eq!(
            state(&site(), &checks_by(1, 20)),
            ProposingState::ChecksUsedUp(Wait::Hours(4))
        );
    }

    /// Ana, on her first day, posted 2 **Solutions** and made 5 statements, the oldest of each
    /// so many hours ago.
    fn both_caps_reached(posted_ago: i64, said_ago: i64) -> InMemorySolutions {
        let hours = Duration::hours;
        InMemorySolutions::default()
            .with_removed_at(ana().id(), [NOW - hours(posted_ago), NOW - hours(1)])
            .with_logged_at(ana().id(), [NOW - hours(said_ago)])
            .with_logged_at(ana().id(), [NOW - hours(1); 4])
    }

    #[test]
    fn one_of_the_two_caps_reached_leaves_it_open() {
        let moments = [NOW - Duration::hours(2); 5];
        for solutions in [
            InMemorySolutions::default().with_removed_at(ana().id(), moments),
            InMemorySolutions::default().with_logged_at(ana().id(), moments),
        ] {
            let state = state_beside(&site(), &InMemoryChecks::default(), &solutions);

            assert_eq!(state, ProposingState::Open);
        }
    }

    #[test]
    fn both_caps_reached_close_it_until_the_first_of_them_opens() {
        let on_posts = |hours| ProposingCap::OnPosts(CapReached::FirstDay(Wait::Hours(hours)));
        let on_statements =
            |hours| ProposingCap::OnStatements(CapReached::FirstDay(Wait::Hours(hours)));
        for (posted_ago, said_ago, opens_first) in [
            (20, 10, on_posts(4)),
            (10, 20, on_statements(4)),
            (20, 20, on_posts(4)),
        ] {
            let solutions = both_caps_reached(posted_ago, said_ago);

            assert_eq!(
                state_beside(&site(), &InMemoryChecks::default(), &solutions),
                ProposingState::NothingFits(opens_first)
            );
        }
    }

    #[test]
    fn no_check_left_is_told_before_the_two_caps() {
        assert_eq!(
            state_beside(&site(), &checks_by(1, 20), &both_caps_reached(20, 20)),
            ProposingState::ChecksUsedUp(Wait::Hours(4))
        );
    }

    #[test]
    fn a_blocked_member_is_told_of_the_block_even_with_no_check_left() {
        let block = Block::new(ReportReason::SpamOrAdvertising, None, NOW).unwrap();
        let members = site().with_block(&address("ana"), block);

        assert_eq!(state(&members, &checks_by(1, 20)), ProposingState::Blocked);
    }

    #[test]
    fn a_failed_read_is_a_repository_error() {
        let checks = InMemoryChecks::default();
        checks.fail();

        let solutions = InMemorySolutions::default();
        let state = block_on(proposing_state(&site(), &checks, &solutions, &ana(), NOW));

        assert_eq!(state, Err(RepositoryError));
    }
}
