use time::OffsetDateTime;

use super::ports::RepositoryCheckRepository;
use crate::members::Member;
use crate::members::application::{MemberRepository, RepositoryError, may_write};
use crate::problems::{StoredPosts, Wait};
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
}

/// Whether the **Member** `member` may propose a **Solution** at `now`, so the block tells them
/// before they give an address rather than after.
///
/// It answers what [`check_repository`](super::check_repository) would, from the same checks in
/// the same order, leaving out those that need the address: a Member who may not write, as
/// [`may_write`] answers, is [`ProposingState::Blocked`]; then [`REPOSITORY_CHECK_CAPS`] judge
/// one more check. A posting cap reached closes nothing here: the **Repository** may be a
/// **Solution** already, which no posting cap refuses, and the site cannot know before it has
/// the address. The consent check is left to the page, as for the form that posts a **Problem**.
///
/// # Errors
///
/// [`RepositoryError`] when storage failed.
pub async fn proposing_state<M: MemberRepository, C: RepositoryCheckRepository>(
    members: &M,
    checks: &C,
    member: &Member,
    now: OffsetDateTime,
) -> Result<ProposingState, RepositoryError> {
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
    Ok(match judged {
        Ok(_) => ProposingState::Open,
        Err(reached) => ProposingState::ChecksUsedUp(reached.wait()),
    })
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use pollster::block_on;
    use time::Duration;

    use super::super::fakes::InMemoryChecks;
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
        block_on(proposing_state(members, checks, &ana(), NOW)).unwrap()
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

        let state = block_on(proposing_state(&site(), &checks, &ana(), NOW));

        assert_eq!(state, Err(RepositoryError));
    }
}
