use time::OffsetDateTime;

use super::ports::{MemberRepository, RepositoryError};

/// Lifts every block that has lapsed at `now`, on a **Login** and on the block list of those
/// who left the site, so none is kept past its review date (ADR 0020). The hourly cleanup
/// runs it; until it does, a lapsed block already stops nobody, and a lapsed entry of the
/// list blocks nobody who comes back.
///
/// # Errors
///
/// [`RepositoryError`] when storage failed; the list is still cleaned when the Logins could
/// not be, and the next run lifts what is left.
pub async fn lift_lapsed_blocks<M: MemberRepository>(
    members: &M,
    now: OffsetDateTime,
) -> Result<(), RepositoryError> {
    let lifted = members.lift_blocks(now).await;
    let deleted = members.delete_listed_blocks(now).await;
    lifted.and(deleted)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use pollster::block_on;
    use time::Duration;

    use super::super::fakes::{InMemoryMembers, NOW, address, member};
    use super::*;
    use crate::members::Block;
    use crate::reports::ReportReason;

    fn until(until: OffsetDateTime) -> Block {
        Block::from_storage(ReportReason::Other, until)
    }

    #[test]
    fn exactly_the_blocks_that_lapsed_by_now_are_lifted() {
        let kept = until(NOW + Duration::SECOND);
        let members = InMemoryMembers::default()
            .with_login(&address("ana"), &member(1, "ana"))
            .with_login(&address("beto"), &member(2, "beto"))
            .with_login(&address("carla"), &member(3, "carla"))
            .with_block(&address("ana"), kept)
            .with_block(&address("beto"), until(NOW))
            .with_block(&address("carla"), until(NOW - Duration::days(3)));

        block_on(lift_lapsed_blocks(&members, NOW)).unwrap();

        assert_eq!(members.blocks_by_login(), [(address("ana"), kept)]);
    }

    #[test]
    fn exactly_the_entries_of_the_block_list_that_lapsed_by_now_are_deleted() {
        let kept = until(NOW + Duration::SECOND);
        let members = InMemoryMembers::default()
            .with_listed_block(&address("ana"), kept)
            .with_listed_block(&address("beto"), until(NOW))
            .with_listed_block(&address("carla"), until(NOW - Duration::days(3)));

        block_on(lift_lapsed_blocks(&members, NOW)).unwrap();

        assert_eq!(members.listed_blocks(), [(address("ana"), kept)]);
    }

    #[test]
    fn a_repository_that_fails_is_an_error() {
        let members = InMemoryMembers::default();
        members.fail();

        assert_eq!(
            block_on(lift_lapsed_blocks(&members, NOW)),
            Err(RepositoryError)
        );
    }
}
