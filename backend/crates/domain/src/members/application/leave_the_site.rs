use time::OffsetDateTime;

use super::ports::{MemberRepository, RepositoryError};
use crate::members::MemberId;

/// The **Member** `member_id` leaves the site at `now` and is erased at once (ADR 0017).
///
/// It is what "Sí, dejar el sitio" runs for the Member who pressed it, and what the Operator
/// runs for a Member who asked by email. Nothing confirms it here: the confirmation page is
/// the guard, and no **Login code** is asked for.
///
/// Storage erases the Member, their **Logins**, their consent, every session of theirs and
/// everything kept for their address, retires their **Username** and records the departure,
/// all of it or nothing. Someone who comes back with the same address is a new Member, and
/// cannot pick the old Username. A block does not end with leaving: each **Blocked** Login
/// joins the block list, and someone who comes back through it is Blocked again (ADR 0020).
///
/// Answers whether a Member left: `false` when `member_id` is no Member's, as when they had
/// already left from another device, and then nothing changes.
///
/// # Errors
///
/// [`RepositoryError`] when the Member could not be erased; they are still a Member, with
/// everything as it was.
pub async fn leave_the_site<M: MemberRepository>(
    members: &M,
    member_id: MemberId,
    now: OffsetDateTime,
) -> Result<bool, RepositoryError> {
    members.erase(member_id, now).await
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use pollster::block_on;
    use time::Duration;
    use uuid::Uuid;

    use super::super::fakes::{InMemoryMembers, NOW, address, attempt_key, key, member};
    use super::super::ports::MemberCreation;
    use super::*;
    use crate::members::application::may_write;
    use crate::members::{Block, Departure, Member, Session, Username};
    use crate::reports::ReportReason;

    /// The site with two **Members**: José, logged in on two devices, and bea.
    fn site() -> InMemoryMembers {
        let jose = member(1, "José");
        let bea = member(2, "bea");
        InMemoryMembers::default()
            .with_login(&address("jose"), &jose)
            .with_login(&address("bea"), &bea)
            .with_session(Session::start(key(1), jose.id(), NOW))
            .with_session(Session::start(key(2), jose.id(), NOW))
            .with_session(Session::start(key(3), bea.id(), NOW))
    }

    /// Whoever holds a **Pending login** for `name@correo.com` asks to be the **Member**
    /// `username`.
    fn become_a_member(members: &InMemoryMembers, name: &str, username: &str) -> MemberCreation {
        let newcomer = Member::new(
            MemberId::new(Uuid::from_u128(9)),
            Username::new(username).unwrap(),
            1,
            NOW,
        );
        let session = Session::start(key(9), newcomer.id(), NOW);
        block_on(members.create(&newcomer, &address(name), &session, attempt_key(9))).unwrap()
    }

    #[test]
    fn a_member_who_leaves_is_erased_with_their_login() {
        let members = site();
        let jose = member(1, "José");

        let left = block_on(leave_the_site(&members, jose.id(), NOW));

        assert_eq!(left, Ok(true));
        assert_eq!(members.members(), [member(2, "bea")]);
        let login = block_on(members.find_by_email_login(&address("jose")));
        assert_eq!(login, Ok(None));
    }

    #[test]
    fn leaving_ends_every_session_of_the_member_and_nobody_elses() {
        let members = site();

        block_on(leave_the_site(&members, member(1, "José").id(), NOW)).unwrap();

        let [session] = members.sessions().try_into().unwrap();
        assert_eq!(session.token_hash(), key(3));
    }

    #[test]
    fn leaving_records_the_departure_with_the_members_id_and_the_moment() {
        let members = site();
        let jose = member(1, "José");
        let moment = NOW + Duration::minutes(5);

        block_on(leave_the_site(&members, jose.id(), moment)).unwrap();

        assert_eq!(members.departures(), [Departure::record(jose.id(), moment)]);
    }

    #[test]
    fn nobody_can_take_the_username_of_a_member_who_left() {
        let members = site();

        block_on(leave_the_site(&members, member(1, "José").id(), NOW)).unwrap();

        let creation = become_a_member(&members, "carla", "JOSE");
        assert_eq!(creation, MemberCreation::Refused);
    }

    #[test]
    fn the_address_of_a_member_who_left_can_become_a_new_member_under_another_username() {
        let members = site();
        block_on(leave_the_site(&members, member(1, "José").id(), NOW)).unwrap();

        let same_name = become_a_member(&members, "jose", "José");
        let new_name = become_a_member(&members, "jose", "pepe");

        assert_eq!(same_name, MemberCreation::Refused);
        assert_eq!(new_name, MemberCreation::Created);
        let login = block_on(members.find_by_email_login(&address("jose")));
        assert_eq!(login, Ok(Some(MemberId::new(Uuid::from_u128(9)))));
    }

    fn spam_block() -> Block {
        Block::new(ReportReason::SpamOrAdvertising, None, NOW).unwrap()
    }

    /// Whether the **Member** who came back as [`become_a_member`] stores them may write.
    fn newcomer_may_write(members: &InMemoryMembers) -> bool {
        block_on(may_write(members, MemberId::new(Uuid::from_u128(9)), NOW)).unwrap()
    }

    #[test]
    fn a_blocked_member_who_leaves_and_comes_back_through_the_same_login_is_still_blocked() {
        let members = site().with_block(&address("jose"), spam_block());
        block_on(leave_the_site(&members, member(1, "José").id(), NOW)).unwrap();
        assert_eq!(members.listed_blocks(), [(address("jose"), spam_block())]);

        become_a_member(&members, "jose", "pepe");

        assert!(!newcomer_may_write(&members));
        assert_eq!(members.blocks_by_login(), [(address("jose"), spam_block())]);
        assert_eq!(members.listed_blocks(), []);
    }

    #[test]
    fn a_blocked_member_who_comes_back_through_another_address_is_not_blocked() {
        let members = site().with_block(&address("jose"), spam_block());
        block_on(leave_the_site(&members, member(1, "José").id(), NOW)).unwrap();

        become_a_member(&members, "jose.otra", "pepe");

        assert!(newcomer_may_write(&members));
        assert_eq!(members.listed_blocks(), [(address("jose"), spam_block())]);
    }

    #[test]
    fn a_member_who_leaves_unblocked_or_with_a_lapsed_block_lists_nothing() {
        let lapsed = Block::from_storage(ReportReason::Other, NOW);
        let members = site().with_block(&address("bea"), lapsed);

        block_on(leave_the_site(&members, member(1, "José").id(), NOW)).unwrap();
        block_on(leave_the_site(&members, member(2, "bea").id(), NOW)).unwrap();

        assert_eq!(members.listed_blocks(), []);
    }

    #[test]
    fn leaving_as_nobody_changes_nothing() {
        let members = site();
        let nobody = MemberId::new(Uuid::from_u128(7));

        let left = block_on(leave_the_site(&members, nobody, NOW));

        assert_eq!(left, Ok(false));
        assert_eq!(members.members(), [member(1, "José"), member(2, "bea")]);
        assert_eq!(members.sessions().len(), 3);
        assert_eq!(members.departures(), []);
    }

    #[test]
    fn a_member_who_already_left_does_not_leave_twice() {
        let members = site();
        let jose = member(1, "José");
        block_on(leave_the_site(&members, jose.id(), NOW)).unwrap();

        let again = block_on(leave_the_site(
            &members,
            jose.id(),
            NOW + Duration::minutes(1),
        ));

        assert_eq!(again, Ok(false));
        assert_eq!(members.departures(), [Departure::record(jose.id(), NOW)]);
    }

    #[test]
    fn a_member_who_cannot_be_erased_is_an_error() {
        let members = site();
        members.fail();

        let left = block_on(leave_the_site(&members, member(1, "José").id(), NOW));

        assert_eq!(left, Err(RepositoryError));
    }
}
