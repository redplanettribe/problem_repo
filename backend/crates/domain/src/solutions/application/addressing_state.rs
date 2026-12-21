use time::OffsetDateTime;

use super::caps::one_more_statement_fits;
use super::ports::SolutionRepository;
use crate::members::Member;
use crate::members::application::{MemberRepository, RepositoryError, may_write};
use crate::problems::application::PostingState;

/// Whether the **Member** `member` may say at `now` that one more **Solution** addresses a
/// **Problem**, so the block on a **Solution's** page tells them before they look for the Problem
/// rather than after.
///
/// It answers what [`say_it_addresses`](super::say_it_addresses) would, from the same checks in
/// the same order, leaving out those that need the **Problem**. A cap it answers is one on
/// statements, never on posts, and never the whole site's, since statements have none. The
/// consent check is left to the page.
///
/// # Errors
///
/// [`RepositoryError`] when storage failed.
pub async fn addressing_state<M, S>(
    members: &M,
    solutions: &S,
    member: &Member,
    now: OffsetDateTime,
) -> Result<PostingState, RepositoryError>
where
    M: MemberRepository,
    S: SolutionRepository,
{
    if !may_write(members, member.id(), now).await? {
        return Ok(PostingState::Blocked);
    }
    Ok(
        match one_more_statement_fits(solutions, member, now).await? {
            Ok(()) => PostingState::Open,
            Err(reached) => PostingState::CapReached(reached),
        },
    )
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use pollster::block_on;
    use time::Duration;

    use super::super::fakes::InMemorySolutions;
    use super::*;
    use crate::members::Block;
    use crate::members::application::fakes::{InMemoryMembers, NOW, address, member};
    use crate::problems::{CapReached, Wait};
    use crate::reports::ReportReason;

    fn ana() -> Member {
        member(1, "ana")
    }

    fn site() -> InMemoryMembers {
        InMemoryMembers::default().with_login(&address("ana"), &ana())
    }

    /// The state of Ana, who said `count` statements 20 hours ago, on her first day.
    fn state(members: &InMemoryMembers, count: usize) -> PostingState {
        let solutions = InMemorySolutions::default()
            .with_logged_at(ana().id(), vec![NOW - Duration::hours(20); count]);
        block_on(addressing_state(members, &solutions, &ana(), NOW)).unwrap()
    }

    #[test]
    fn the_cap_on_statements_closes_it_with_the_wait_until_one_more_fits() {
        assert_eq!(state(&site(), 4), PostingState::Open);
        assert_eq!(
            state(&site(), 5),
            PostingState::CapReached(CapReached::FirstDay(Wait::Hours(4)))
        );
    }

    #[test]
    fn no_cap_on_posting_closes_it() {
        let solutions =
            InMemorySolutions::default().with_removed_at(ana().id(), [NOW - Duration::hours(2); 5]);

        let state = block_on(addressing_state(&site(), &solutions, &ana(), NOW));

        assert_eq!(state, Ok(PostingState::Open));
    }

    #[test]
    fn a_blocked_member_is_told_of_the_block_before_the_cap() {
        let block = Block::new(ReportReason::SpamOrAdvertising, None, NOW).unwrap();
        let members = site().with_block(&address("ana"), block);

        assert_eq!(state(&members, 5), PostingState::Blocked);
    }
}
