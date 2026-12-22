use time::OffsetDateTime;

use super::caps::{one_more_check_fits, one_more_post_fits};
use super::ports::{RepositoryCheckRepository, SolutionRepository};
use crate::members::Member;
use crate::members::application::{MemberRepository, RepositoryError, may_write};
use crate::problems::Wait;
use crate::problems::application::PostingState;

/// Whether a **Member** may post a **Solution** now, as the pages that start from its
/// **Repository** ask before they give its address and before they write the rest.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SolutionPostingState {
    /// Whether one more **Solution** of theirs fits. It closes both steps.
    pub posting: PostingState,
    /// The wait until one more check of a **Repository** fits, when they used theirs up. It
    /// closes the first step alone: one they made already serves the second. `None` too for a
    /// **Blocked** **Member**, who waits for nothing.
    pub checks_used_up: Option<Wait>,
}

/// Whether the **Member** `member` may post a **Solution** at `now` with no **Problem** named yet,
/// so the site tells them before they write rather than after.
///
/// It answers what [`check_standalone_repository`](super::check_standalone_repository) and
/// [`post_solution`](super::post_solution) would of a new **Repository**, leaving out what needs
/// its address or the text. Unlike [`proposing_state`](super::proposing_state) it reads no cap on
/// statements, since a **Repository** that is a **Solution** already leads to that one's page,
/// which has its own. The consent check is left to the page.
///
/// # Errors
///
/// [`RepositoryError`] when storage failed.
pub async fn solution_posting_state<M, C, S>(
    members: &M,
    checks: &C,
    solutions: &S,
    member: &Member,
    now: OffsetDateTime,
) -> Result<SolutionPostingState, RepositoryError>
where
    M: MemberRepository,
    C: RepositoryCheckRepository,
    S: SolutionRepository,
{
    if !may_write(members, member.id(), now).await? {
        return Ok(SolutionPostingState {
            posting: PostingState::Blocked,
            checks_used_up: None,
        });
    }
    let posting = match one_more_post_fits(solutions, member, now).await? {
        Ok(()) => PostingState::Open,
        Err(reached) => PostingState::CapReached(reached),
    };
    Ok(SolutionPostingState {
        posting,
        checks_used_up: one_more_check_fits(checks, member, now).await?.err(),
    })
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
    use crate::problems::CapReached;
    use crate::reports::ReportReason;

    fn ana() -> Member {
        member(1, "ana")
    }

    fn site() -> InMemoryMembers {
        InMemoryMembers::default().with_login(&address("ana"), &ana())
    }

    /// The state of Ana, who asked for `checks` checks 20 hours ago and posted `posts`
    /// **Solutions** 2 hours ago.
    fn state(members: &InMemoryMembers, checks: usize, posts: usize) -> SolutionPostingState {
        let checks = InMemoryChecks::default()
            .with_checks_at(ana().id(), vec![NOW - Duration::hours(20); checks]);
        let solutions = InMemorySolutions::default()
            .with_removed_at(ana().id(), vec![NOW - Duration::hours(2); posts]);
        block_on(solution_posting_state(
            members,
            &checks,
            &solutions,
            &ana(),
            NOW,
        ))
        .unwrap()
    }

    #[test]
    fn each_cap_is_told_apart_from_the_other_with_its_wait() {
        let first_day = PostingState::CapReached(CapReached::FirstDay(Wait::Hours(22)));
        for (checks, posts, posting, checks_used_up) in [
            (19, 1, PostingState::Open, None),
            (20, 0, PostingState::Open, Some(Wait::Hours(4))),
            (0, 2, first_day, None),
            (20, 2, first_day, Some(Wait::Hours(4))),
        ] {
            assert_eq!(
                state(&site(), checks, posts),
                SolutionPostingState {
                    posting,
                    checks_used_up,
                }
            );
        }
    }

    #[test]
    fn a_blocked_member_is_told_of_the_block_alone() {
        let block = Block::new(ReportReason::SpamOrAdvertising, None, NOW).unwrap();
        let members = site().with_block(&address("ana"), block);

        assert_eq!(
            state(&members, 20, 2),
            SolutionPostingState {
                posting: PostingState::Blocked,
                checks_used_up: None,
            }
        );
    }
}
