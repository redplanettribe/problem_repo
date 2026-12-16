use time::OffsetDateTime;

use super::block_member::BlockMemberError;
use super::ports::{MemberRepository, PostsHidden};
use crate::members::{Block, MemberId};
use crate::problems::Hiding;
use crate::reports::ReportReason;

/// What [`block_member_hiding_posts`] recorded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BlockRecorded {
    /// The block now on every **Login** of the **Member**.
    pub block: Block,
    /// How many of the Member's posts were hidden with it.
    pub posts_hidden: PostsHidden,
}

/// A maintainer blocks the **Member** `member_id` as [`super::block_member`] does, and in the
/// same step hides every **Problem** and every **Solution** they posted, at `now`, for the
/// block's reason and with no note, so that cleaning up after a flood is one command (specs
/// #202 and #333). A post already **Hidden** keeps its own reason, note and time. Unblocking
/// shows none of them again: a maintainer shows each one that deserves it.
///
/// What they said that other people's Solutions address stays: a maintainer withdraws
/// those one by one.
///
/// # Errors
///
/// [`BlockMemberError`]: `until` is not after `now`, the Member has no Login, or storage
/// failed. Then no Login is Blocked and no post is Hidden.
pub async fn block_member_hiding_posts<M: MemberRepository>(
    members: &M,
    member_id: MemberId,
    reason: ReportReason,
    until: Option<OffsetDateTime>,
    now: OffsetDateTime,
) -> Result<BlockRecorded, BlockMemberError> {
    let block = Block::new(reason, until, now)?;
    let hiding = Hiding::new(reason, "", now);
    let posts_hidden = members
        .block_hiding_posts(member_id, &block, &hiding)
        .await?
        .ok_or(BlockMemberError::NoMember)?;
    Ok(BlockRecorded {
        block,
        posts_hidden,
    })
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use pollster::block_on;
    use time::Duration;

    use super::super::fakes::{InMemoryMembers, NOW, address, member};
    use super::*;
    use crate::problems::PostKind::{Problem, Solution};

    fn site() -> InMemoryMembers {
        InMemoryMembers::default()
            .with_login(&address("ana"), &member(1, "ana"))
            .with_login(&address("beto"), &member(2, "beto"))
    }

    fn ana() -> MemberId {
        member(1, "ana").id()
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

    /// Ana posted two shown **Problems**, a shown **Solution** and one of each already
    /// **Hidden**, and Beto one of each.
    fn site_with_posts() -> InMemoryMembers {
        site()
            .with_post(Problem, ana(), None)
            .with_post(Problem, beto(), None)
            .with_post(Problem, ana(), Some(earlier_hiding()))
            .with_post(Problem, ana(), None)
            .with_post(Solution, ana(), None)
            .with_post(Solution, beto(), None)
            .with_post(Solution, ana(), Some(earlier_hiding()))
    }

    #[test]
    fn hiding_the_posts_hides_each_shown_post_of_the_member_for_the_blocks_reason() {
        let members = site_with_posts();

        let recorded = block_on(block_member_hiding_posts(
            &members,
            ana(),
            ReportReason::SpamOrAdvertising,
            None,
            NOW,
        ))
        .unwrap();

        let by_the_block = Hiding::new(ReportReason::SpamOrAdvertising, "", NOW);
        assert_eq!(
            recorded.posts_hidden,
            PostsHidden {
                problems: 2,
                solutions: 1
            }
        );
        assert_eq!(
            members.blocks_by_login(),
            [(address("ana"), recorded.block)]
        );
        assert_eq!(
            members.posts(),
            [
                (Problem, ana(), Some(by_the_block.clone())),
                (Problem, beto(), None),
                (Problem, ana(), Some(earlier_hiding())),
                (Problem, ana(), Some(by_the_block.clone())),
                (Solution, ana(), Some(by_the_block)),
                (Solution, beto(), None),
                (Solution, ana(), Some(earlier_hiding())),
            ]
        );
    }

    #[test]
    fn a_member_who_posted_nothing_is_blocked_with_no_post_hidden() {
        let members = site().with_post(Problem, beto(), None);

        let recorded = block_on(block_member_hiding_posts(
            &members,
            ana(),
            ReportReason::Other,
            None,
            NOW,
        ))
        .unwrap();

        assert_eq!(
            recorded.posts_hidden,
            PostsHidden {
                problems: 0,
                solutions: 0
            }
        );
        assert_eq!(members.posts(), [(Problem, beto(), None)]);
    }

    #[test]
    fn a_block_refused_hides_nothing() {
        let members = site_with_posts();

        let until_has_passed = block_on(block_member_hiding_posts(
            &members,
            ana(),
            ReportReason::Other,
            Some(NOW),
            NOW,
        ));
        let no_member = block_on(block_member_hiding_posts(
            &members,
            member(3, "carla").id(),
            ReportReason::Other,
            None,
            NOW,
        ));

        assert_eq!(until_has_passed, Err(BlockMemberError::UntilHasPassed));
        assert_eq!(no_member, Err(BlockMemberError::NoMember));
        assert_eq!(members.posts(), site_with_posts().posts());
    }

    #[test]
    fn a_block_that_cannot_be_recorded_is_an_error() {
        let members = site_with_posts();
        members.fail();

        let blocked = block_on(block_member_hiding_posts(
            &members,
            ana(),
            ReportReason::Other,
            None,
            NOW,
        ));

        assert_eq!(
            blocked,
            Err(BlockMemberError::Repository(
                super::super::ports::RepositoryError
            ))
        );
    }
}
