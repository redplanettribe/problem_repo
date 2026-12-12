use time::OffsetDateTime;

use super::ports::{MemberRepository, RepositoryError};
use crate::members::{Block, BlockError, MemberId};
use crate::problems::Hiding;
use crate::reports::ReportReason;

/// Why a **Member** was not blocked. Nothing changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum BlockMemberError {
    /// The date the block was to last until is not after now.
    #[error("a block must last until a later moment")]
    UntilHasPassed,
    /// The **Member** has no **Login** to block, as when they left the site a moment ago.
    #[error("no Member to block")]
    NoMember,
    /// Storage failed.
    #[error(transparent)]
    Repository(#[from] RepositoryError),
}

impl From<BlockError> for BlockMemberError {
    fn from(error: BlockError) -> Self {
        match error {
            BlockError::UntilHasPassed => Self::UntilHasPassed,
        }
    }
}

/// What [`block_member`] recorded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BlockRecorded {
    /// The block now on every **Login** of the **Member**.
    pub block: Block,
    /// How many **Problems** the Member posted were hidden with it, when the maintainer asked
    /// for that; `None` when they did not.
    pub problems_hidden: Option<u64>,
}

/// A maintainer stops the **Member** `member_id` from writing, at `now`, for `reason`, until
/// `until` or for a year (ADR 0020). Every **Login** they have is **Blocked**; a Login
/// already Blocked takes the new block in place of the old one, so blocking again renews it.
///
/// With `hide_posts`, every **Problem** the Member posted is **Hidden** in the same step, at
/// `now`, for the block's reason and with no note, so that cleaning up after a flood is one
/// command (spec #202). A Problem already Hidden keeps its own reason, note and time.
/// Unblocking shows none of them again: a maintainer shows each one that deserves it.
///
/// Nothing else changes: their sessions go on, their Logins still receive **Login codes**,
/// and they may still read, send a **Report** and leave the site.
///
/// # Errors
///
/// [`BlockMemberError`]: `until` is not after `now`, the Member has no Login, or storage
/// failed. Then no Login is Blocked and no Problem is Hidden.
pub async fn block_member<M: MemberRepository>(
    members: &M,
    member_id: MemberId,
    reason: ReportReason,
    until: Option<OffsetDateTime>,
    hide_posts: bool,
    now: OffsetDateTime,
) -> Result<BlockRecorded, BlockMemberError> {
    let block = Block::new(reason, until, now)?;
    let hiding = hide_posts.then(|| Hiding::new(reason, "", now));
    let hidden = members
        .block(member_id, &block, hiding.as_ref())
        .await?
        .ok_or(BlockMemberError::NoMember)?;
    Ok(BlockRecorded {
        block,
        problems_hidden: hide_posts.then_some(hidden),
    })
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use pollster::block_on;
    use time::Duration;

    use super::super::fakes::{InMemoryMembers, NOW, address, member};
    use super::*;

    fn site() -> InMemoryMembers {
        InMemoryMembers::default()
            .with_login(&address("ana"), &member(1, "ana"))
            .with_login(&address("beto"), &member(2, "beto"))
    }

    fn ana() -> MemberId {
        member(1, "ana").id()
    }

    #[test]
    fn a_block_with_no_date_is_recorded_on_the_members_login_for_a_year() {
        let members = site();

        let block = block_on(block_member(
            &members,
            ana(),
            ReportReason::SpamOrAdvertising,
            None,
            false,
            NOW,
        ))
        .unwrap()
        .block;

        assert_eq!(block.reason(), ReportReason::SpamOrAdvertising);
        assert_eq!(block.until(), Block::a_year_after(NOW));
        assert_eq!(members.blocks_by_login(), [(address("ana"), block)]);
    }

    #[test]
    fn a_block_lasts_until_the_date_the_maintainer_gives() {
        let members = site();
        let until = NOW + Duration::days(30);

        let block = block_on(block_member(
            &members,
            ana(),
            ReportReason::PersonalData,
            Some(until),
            false,
            NOW,
        ))
        .unwrap()
        .block;

        assert_eq!(block.until(), until);
        assert_eq!(members.blocks_by_login(), [(address("ana"), block)]);
    }

    #[test]
    fn every_login_of_the_member_is_blocked() {
        let members = site().with_login(&address("ana.otra"), &member(1, "ana"));

        let block = block_on(block_member(
            &members,
            ana(),
            ReportReason::Other,
            None,
            false,
            NOW,
        ))
        .unwrap()
        .block;

        assert_eq!(
            members.blocks_by_login(),
            [(address("ana"), block), (address("ana.otra"), block)]
        );
    }

    #[test]
    fn blocking_again_renews_the_block_with_the_new_reason_and_date() {
        let earlier = Block::new(ReportReason::SpamOrAdvertising, None, NOW).unwrap();
        let members = site().with_block(&address("ana"), earlier);
        let later = NOW + Duration::days(300);

        let renewed = block_on(block_member(
            &members,
            ana(),
            ReportReason::OffensiveOrIllegal,
            None,
            false,
            later,
        ))
        .unwrap()
        .block;

        assert_eq!(renewed.until(), Block::a_year_after(later));
        assert_eq!(members.blocks_by_login(), [(address("ana"), renewed)]);
    }

    #[test]
    fn a_block_until_a_moment_that_has_come_changes_nothing() {
        let members = site();

        let blocked = block_on(block_member(
            &members,
            ana(),
            ReportReason::Other,
            Some(NOW),
            false,
            NOW,
        ));

        assert_eq!(blocked, Err(BlockMemberError::UntilHasPassed));
        assert_eq!(members.blocks_by_login(), []);
    }

    #[test]
    fn blocking_a_member_with_no_login_says_so() {
        let members = site();

        let blocked = block_on(block_member(
            &members,
            member(3, "carla").id(),
            ReportReason::Other,
            None,
            false,
            NOW,
        ));

        assert_eq!(blocked, Err(BlockMemberError::NoMember));
        assert_eq!(members.blocks_by_login(), []);
    }

    #[test]
    fn a_block_that_cannot_be_recorded_is_an_error() {
        let members = site();
        members.fail();

        let blocked = block_on(block_member(
            &members,
            ana(),
            ReportReason::Other,
            None,
            false,
            NOW,
        ));

        assert_eq!(blocked, Err(BlockMemberError::Repository(RepositoryError)));
    }

    fn beto() -> MemberId {
        member(2, "beto").id()
    }

    fn earlier_hiding() -> Hiding {
        Hiding::new(
            ReportReason::PersonalData,
            "Names a neighbour",
            NOW - Duration::days(3),
        )
    }

    /// Ana posted two shown **Problems** and one already **Hidden**, and Beto one.
    fn site_with_posts() -> InMemoryMembers {
        site()
            .with_post(ana(), None)
            .with_post(beto(), None)
            .with_post(ana(), Some(earlier_hiding()))
            .with_post(ana(), None)
    }

    #[test]
    fn hiding_the_posts_hides_each_shown_problem_of_the_member_for_the_blocks_reason() {
        let members = site_with_posts();

        let recorded = block_on(block_member(
            &members,
            ana(),
            ReportReason::SpamOrAdvertising,
            None,
            true,
            NOW,
        ))
        .unwrap();

        let by_the_block = Hiding::new(ReportReason::SpamOrAdvertising, "", NOW);
        assert_eq!(by_the_block.note(), None);
        assert_eq!(recorded.problems_hidden, Some(2));
        assert_eq!(
            members.blocks_by_login(),
            [(address("ana"), recorded.block)]
        );
        assert_eq!(
            members.posts(),
            [
                (ana(), Some(by_the_block.clone())),
                (beto(), None),
                (ana(), Some(earlier_hiding())),
                (ana(), Some(by_the_block)),
            ]
        );
    }

    #[test]
    fn a_member_who_posted_nothing_is_blocked_with_no_problem_hidden() {
        let members = site().with_post(beto(), None);

        let recorded = block_on(block_member(
            &members,
            ana(),
            ReportReason::Other,
            None,
            true,
            NOW,
        ))
        .unwrap();

        assert_eq!(recorded.problems_hidden, Some(0));
        assert_eq!(members.posts(), [(beto(), None)]);
    }

    #[test]
    fn without_hiding_the_posts_no_problem_is_hidden() {
        let members = site_with_posts();

        let recorded = block_on(block_member(
            &members,
            ana(),
            ReportReason::Other,
            None,
            false,
            NOW,
        ))
        .unwrap();

        assert_eq!(recorded.problems_hidden, None);
        assert_eq!(members.posts(), site_with_posts().posts());
    }

    #[test]
    fn a_block_refused_hides_nothing() {
        let members = site_with_posts();

        let until_has_passed = block_on(block_member(
            &members,
            ana(),
            ReportReason::Other,
            Some(NOW),
            true,
            NOW,
        ));
        let no_member = block_on(block_member(
            &members,
            member(3, "carla").id(),
            ReportReason::Other,
            None,
            true,
            NOW,
        ));

        assert_eq!(until_has_passed, Err(BlockMemberError::UntilHasPassed));
        assert_eq!(no_member, Err(BlockMemberError::NoMember));
        assert_eq!(members.posts(), site_with_posts().posts());
    }
}
