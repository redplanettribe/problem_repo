use time::OffsetDateTime;

use super::ports::{MemberRepository, RepositoryError};
use crate::members::MemberId;

/// Whether the **Member** `member_id` may write at `now`: post a **Problem**, and in later
/// specs cast a **Vote**, propose a **Solution** or edit. It is the one place that answers it
/// (spec #202), so every write asks here.
///
/// A Member may not write while one of their **Logins** carries a block still in force
/// (ADR 0020). A block stops counting the moment it lapses, before the hourly cleanup lifts
/// it. Nothing else of the site asks: a **Blocked** Member still logs in, reads, sends a
/// **Report** and leaves the site.
///
/// # Errors
///
/// [`RepositoryError`] when storage failed; the write is then not made.
pub async fn may_write<M: MemberRepository>(
    members: &M,
    member_id: MemberId,
    now: OffsetDateTime,
) -> Result<bool, RepositoryError> {
    let blocks = members.blocks(member_id).await?;
    Ok(!blocks.iter().any(|block| block.is_in_force_at(now)))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use pollster::block_on;
    use time::Duration;

    use super::super::block_member::block_member;
    use super::super::fakes::{InMemoryMembers, NOW, address, member};
    use super::*;
    use crate::members::Block;
    use crate::reports::ReportReason;

    fn ana() -> MemberId {
        member(1, "ana").id()
    }

    fn site() -> InMemoryMembers {
        InMemoryMembers::default()
            .with_login(&address("ana"), &member(1, "ana"))
            .with_login(&address("beto"), &member(2, "beto"))
    }

    /// Blocks Ana at [`NOW`] as the maintainer's command does, until `until` or for a year.
    fn ana_blocked(until: Option<OffsetDateTime>) -> (InMemoryMembers, Block) {
        let members = site();
        let block = block_on(block_member(
            &members,
            ana(),
            ReportReason::Other,
            until,
            false,
            NOW,
        ))
        .unwrap()
        .block;
        (members, block)
    }

    #[test]
    fn a_member_who_was_never_blocked_may_write() {
        let members = site();

        assert_eq!(block_on(may_write(&members, ana(), NOW)), Ok(true));
    }

    #[test]
    fn a_blocked_member_may_not_write_for_the_year_a_block_with_no_date_lasts() {
        let (members, _) = ana_blocked(None);
        let last_moment = Block::a_year_after(NOW) - Duration::SECOND;

        assert_eq!(block_on(may_write(&members, ana(), NOW)), Ok(false));
        assert_eq!(block_on(may_write(&members, ana(), last_moment)), Ok(false));
        assert_eq!(
            block_on(may_write(&members, ana(), Block::a_year_after(NOW))),
            Ok(true)
        );
    }

    #[test]
    fn a_member_blocked_until_a_date_may_write_again_exactly_on_it() {
        let until = NOW + Duration::days(30);
        let (members, _) = ana_blocked(Some(until));

        assert_eq!(
            block_on(may_write(&members, ana(), until - Duration::SECOND)),
            Ok(false)
        );
        assert_eq!(block_on(may_write(&members, ana(), until)), Ok(true));
    }

    #[test]
    fn a_renewed_block_stops_the_member_until_its_new_date() {
        let (members, first) = ana_blocked(None);
        let renewed_at = first.until() - Duration::DAY;
        block_on(block_member(
            &members,
            ana(),
            ReportReason::Other,
            None,
            false,
            renewed_at,
        ))
        .unwrap();

        assert_eq!(
            block_on(may_write(&members, ana(), first.until())),
            Ok(false)
        );
        assert_eq!(
            block_on(may_write(&members, ana(), Block::a_year_after(renewed_at))),
            Ok(true)
        );
    }

    #[test]
    fn a_member_unblocked_may_write_again() {
        let (members, _) = ana_blocked(None);

        block_on(super::super::unblock_member::unblock_member(
            &members,
            ana(),
        ))
        .unwrap();

        assert_eq!(block_on(may_write(&members, ana(), NOW)), Ok(true));
    }

    #[test]
    fn a_block_on_one_member_leaves_another_free_to_write() {
        let (members, _) = ana_blocked(None);

        assert_eq!(
            block_on(may_write(&members, member(2, "beto").id(), NOW)),
            Ok(true)
        );
    }

    #[test]
    fn a_member_with_one_blocked_login_among_others_may_not_write() {
        let block = Block::new(ReportReason::Other, None, NOW).unwrap();
        let members = site()
            .with_login(&address("ana.otra"), &member(1, "ana"))
            .with_block(&address("ana.otra"), block);

        assert_eq!(block_on(may_write(&members, ana(), NOW)), Ok(false));
    }

    #[test]
    fn a_repository_that_fails_is_an_error() {
        let members = site();
        members.fail();

        assert_eq!(
            block_on(may_write(&members, ana(), NOW)),
            Err(RepositoryError)
        );
    }
}
