use time::OffsetDateTime;

use super::ports::{MemberRepository, RepositoryError};
use crate::members::{Block, BlockError, MemberId};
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

/// A maintainer stops the **Member** `member_id` from writing, at `now`, for `reason`, until
/// `until` or for a year (ADR 0020). Every **Login** they have is **Blocked**; a Login
/// already Blocked takes the new block in place of the old one, so blocking again renews it.
/// Answers the block recorded.
///
/// Nothing else changes: their sessions go on, their Logins still receive **Login codes**,
/// and they may still read, send a **Report** and leave the site.
///
/// # Errors
///
/// [`BlockMemberError`]: `until` is not after `now`, the Member has no Login, or storage
/// failed.
pub async fn block_member<M: MemberRepository>(
    members: &M,
    member_id: MemberId,
    reason: ReportReason,
    until: Option<OffsetDateTime>,
    now: OffsetDateTime,
) -> Result<Block, BlockMemberError> {
    let block = Block::new(reason, until, now)?;
    if members.block(member_id, &block).await? {
        Ok(block)
    } else {
        Err(BlockMemberError::NoMember)
    }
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
            NOW,
        ))
        .unwrap();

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
            NOW,
        ))
        .unwrap();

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
            NOW,
        ))
        .unwrap();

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
            later,
        ))
        .unwrap();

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
            NOW,
        ));

        assert_eq!(blocked, Err(BlockMemberError::Repository(RepositoryError)));
    }
}
