use time::OffsetDateTime;

use super::ports::{MemberRepository, RepositoryError};
use crate::members::{CommentsOnLeaving, MemberId};

/// Applies again the leave of the **Member** `member_id`, who left the site at `departed_at`,
/// to a database restored from a backup taken before they left (ADR 0017).
///
/// The backup holds them as they were, so storage erases them as leaving did, all of it or
/// nothing, their **Comments** too when `comments` says they chose so. The record of their departure, which the backup does not hold either, is kept
/// again with the moment they left, not the moment of the restore, so that it ages as it
/// would have. It is recorded even when the backup holds no such Member, as when they became
/// one after it was taken: the record is what shows the leave was honoured.
///
/// Applying it twice changes nothing more. Answers whether the Member was back and is erased.
///
/// # Errors
///
/// [`RepositoryError`] when the leave could not be applied; everything is as it was.
pub async fn reapply_leave<M: MemberRepository>(
    members: &M,
    member_id: MemberId,
    comments: CommentsOnLeaving,
    departed_at: OffsetDateTime,
) -> Result<bool, RepositoryError> {
    members.erase_again(member_id, comments, departed_at).await
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use pollster::block_on;
    use time::Duration;

    use super::super::fakes::{InMemoryMembers, NOW, address, key, member};
    use super::super::leave_the_site;
    use super::*;
    use crate::members::CommentsOnLeaving::{Remove, Stay};
    use crate::members::{Departure, Session};

    /// When José left, some days before [`NOW`], when the backup is restored.
    const LEFT_AT: OffsetDateTime = NOW.saturating_sub(Duration::days(3));

    /// The site as a backup taken before José left holds it: José, logged in, and bea.
    fn restored_site() -> InMemoryMembers {
        let jose = member(1, "José");
        let bea = member(2, "bea");
        InMemoryMembers::default()
            .with_login(&address("jose"), &jose)
            .with_login(&address("bea"), &bea)
            .with_session(Session::start(key(1), jose.id(), NOW))
            .with_session(Session::start(key(2), bea.id(), NOW))
    }

    #[test]
    fn a_member_a_restore_brought_back_is_erased_again() {
        let members = restored_site();
        let jose = member(1, "José");

        let erased = block_on(reapply_leave(&members, jose.id(), Stay, LEFT_AT));

        assert_eq!(erased, Ok(true));
        assert_eq!(members.members(), [member(2, "bea")]);
        let login = block_on(members.find_by_email_login(&address("jose")));
        assert_eq!(login, Ok(None));
        let [session] = members.sessions().try_into().unwrap();
        assert_eq!(session.token_hash(), key(2));
    }

    #[test]
    fn the_departure_is_recorded_again_with_the_moment_the_member_left() {
        let members = restored_site();
        let jose = member(1, "José");

        block_on(reapply_leave(&members, jose.id(), Stay, LEFT_AT)).unwrap();

        assert_eq!(
            members.departures(),
            [Departure::record(jose.id(), Stay, LEFT_AT)]
        );
    }

    #[test]
    fn a_restored_site_ends_as_the_leave_left_it() {
        let left = restored_site();
        let restored = restored_site();
        let jose = member(1, "José");
        let store = crate::images::application::fakes::InMemoryStore::default();
        block_on(leave_the_site(&left, &store, jose.id(), Stay, LEFT_AT)).unwrap();

        block_on(reapply_leave(&restored, jose.id(), Stay, LEFT_AT)).unwrap();

        assert_eq!(restored.members(), left.members());
        assert_eq!(restored.sessions(), left.sessions());
        assert_eq!(restored.departures(), left.departures());
        assert_eq!(restored.retired_usernames(), left.retired_usernames());
    }

    #[test]
    fn a_leave_that_removed_the_comments_removes_them_again() {
        let jose = member(1, "José").id();
        let bea = member(2, "bea").id();
        let members = restored_site()
            .with_comment(jose, None)
            .with_comment(bea, None);

        block_on(reapply_leave(&members, jose, Remove, LEFT_AT)).unwrap();

        assert_eq!(members.comments(), [(bea, None)]);
        assert_eq!(
            members.departures(),
            [Departure::record(jose, Remove, LEFT_AT)]
        );
    }

    #[test]
    fn applying_a_leave_twice_changes_nothing_more() {
        let members = restored_site();
        let jose = member(1, "José");
        block_on(reapply_leave(&members, jose.id(), Stay, LEFT_AT)).unwrap();

        let again = block_on(reapply_leave(&members, jose.id(), Stay, LEFT_AT));

        assert_eq!(again, Ok(false));
        assert_eq!(members.members(), [member(2, "bea")]);
        assert_eq!(
            members.departures(),
            [Departure::record(jose.id(), Stay, LEFT_AT)]
        );
        assert_eq!(members.retired_usernames(), ["jose"]);
    }

    #[test]
    fn a_member_brought_back_beside_their_departure_is_erased_without_a_second_record() {
        let jose = member(1, "José");
        let members = restored_site().with_departure(Departure::record(jose.id(), Stay, LEFT_AT));

        let erased = block_on(reapply_leave(&members, jose.id(), Stay, NOW));

        assert_eq!(erased, Ok(true));
        assert_eq!(
            members.departures(),
            [Departure::record(jose.id(), Stay, LEFT_AT)]
        );
    }

    #[test]
    fn the_departure_of_a_member_the_backup_never_held_is_recorded_again() {
        let members = restored_site();
        let carla = member(3, "carla");

        let erased = block_on(reapply_leave(&members, carla.id(), Stay, LEFT_AT));

        assert_eq!(erased, Ok(false));
        assert_eq!(members.members().len(), 2);
        assert_eq!(
            members.departures(),
            [Departure::record(carla.id(), Stay, LEFT_AT)]
        );
    }

    #[test]
    fn a_leave_that_cannot_be_applied_again_is_an_error() {
        let members = restored_site();
        members.fail();

        let erased = block_on(reapply_leave(
            &members,
            member(1, "José").id(),
            Stay,
            LEFT_AT,
        ));

        assert_eq!(erased, Err(RepositoryError));
    }
}
