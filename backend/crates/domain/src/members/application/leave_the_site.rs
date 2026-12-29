use time::OffsetDateTime;

use super::avatar_object::delete_avatar_object;
use super::ports::{MemberRepository, RepositoryError};
use crate::images::application::ObjectStore;
use crate::members::{CommentsOnLeaving, MemberId};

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
/// Their **Comments** stay, posted by nobody, unless `comments` says to **Remove** them: every one
/// then goes in the same step, as removing each would take it, and the departure records the choice.
///
/// Their **Avatar** is erased at once too (ADR 0021): its key goes with their row, and its
/// object is deleted from `store` once the erasure is stored; a store that fails to delete it
/// leaves it for the hourly cleanup and fails nothing.
///
/// Answers whether a Member left: `false` when `member_id` is no Member's, as when they had
/// already left from another device, and then nothing changes.
///
/// # Errors
///
/// [`RepositoryError`] when the Member could not be erased; they are still a Member, with
/// everything as it was.
pub async fn leave_the_site<M, S>(
    members: &M,
    store: &S,
    member_id: MemberId,
    comments: CommentsOnLeaving,
    now: OffsetDateTime,
) -> Result<bool, RepositoryError>
where
    M: MemberRepository,
    S: ObjectStore,
{
    let Some(erased) = members.erase(member_id, comments, now).await? else {
        return Ok(false);
    };
    if let Some(avatar) = &erased.avatar {
        delete_avatar_object(store, avatar).await;
    }
    Ok(true)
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
    use crate::images::application::fakes::InMemoryStore;
    use crate::members::CommentsOnLeaving::{Remove, Stay};
    use crate::members::application::may_write;
    use crate::members::{AvatarKey, Block, Departure, Member, Session, Username};
    use crate::reports::ReportReason;

    fn store() -> InMemoryStore {
        InMemoryStore::default()
    }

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

        let left = block_on(leave_the_site(&members, &store(), jose.id(), Stay, NOW));

        assert_eq!(left, Ok(true));
        assert_eq!(members.members(), [member(2, "bea")]);
        let login = block_on(members.find_by_email_login(&address("jose")));
        assert_eq!(login, Ok(None));
    }

    #[test]
    fn leaving_ends_every_session_of_the_member_and_nobody_elses() {
        let members = site();

        block_on(leave_the_site(
            &members,
            &store(),
            member(1, "José").id(),
            Stay,
            NOW,
        ))
        .unwrap();

        let [session] = members.sessions().try_into().unwrap();
        assert_eq!(session.token_hash(), key(3));
    }

    #[test]
    fn leaving_records_the_departure_with_the_members_id_and_the_moment() {
        let members = site();
        let jose = member(1, "José");
        let moment = NOW + Duration::minutes(5);

        block_on(leave_the_site(&members, &store(), jose.id(), Stay, moment)).unwrap();

        assert_eq!(
            members.departures(),
            [Departure::record(jose.id(), Stay, moment)]
        );
    }

    #[test]
    fn the_comments_of_a_member_go_only_when_they_chose_so_and_the_departure_says_it() {
        let jose = member(1, "José").id();
        let bea = member(2, "bea").id();
        for (choice, left) in [(Stay, vec![jose, bea]), (Remove, vec![bea])] {
            let members = site().with_comment(jose, None).with_comment(bea, None);

            block_on(leave_the_site(&members, &store(), jose, choice, NOW)).unwrap();

            let posters: Vec<_> = members.comments().into_iter().map(|(id, _)| id).collect();
            assert_eq!(posters, left, "{choice:?}");
            assert_eq!(members.departures(), [Departure::record(jose, choice, NOW)]);
        }
    }

    #[test]
    fn nobody_can_take_the_username_of_a_member_who_left() {
        let members = site();

        block_on(leave_the_site(
            &members,
            &store(),
            member(1, "José").id(),
            Stay,
            NOW,
        ))
        .unwrap();

        let creation = become_a_member(&members, "carla", "JOSE");
        assert_eq!(creation, MemberCreation::Refused);
    }

    #[test]
    fn the_address_of_a_member_who_left_can_become_a_new_member_under_another_username() {
        let members = site();
        block_on(leave_the_site(
            &members,
            &store(),
            member(1, "José").id(),
            Stay,
            NOW,
        ))
        .unwrap();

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
        block_on(leave_the_site(
            &members,
            &store(),
            member(1, "José").id(),
            Stay,
            NOW,
        ))
        .unwrap();
        assert_eq!(members.listed_blocks(), [(address("jose"), spam_block())]);

        become_a_member(&members, "jose", "pepe");

        assert!(!newcomer_may_write(&members));
        assert_eq!(members.blocks_by_login(), [(address("jose"), spam_block())]);
        assert_eq!(members.listed_blocks(), []);
    }

    #[test]
    fn a_blocked_member_who_comes_back_through_another_address_is_not_blocked() {
        let members = site().with_block(&address("jose"), spam_block());
        block_on(leave_the_site(
            &members,
            &store(),
            member(1, "José").id(),
            Stay,
            NOW,
        ))
        .unwrap();

        become_a_member(&members, "jose.otra", "pepe");

        assert!(newcomer_may_write(&members));
        assert_eq!(members.listed_blocks(), [(address("jose"), spam_block())]);
    }

    #[test]
    fn a_member_who_leaves_unblocked_or_with_a_lapsed_block_lists_nothing() {
        let lapsed = Block::from_storage(ReportReason::Other, NOW);
        let members = site().with_block(&address("bea"), lapsed);

        block_on(leave_the_site(
            &members,
            &store(),
            member(1, "José").id(),
            Stay,
            NOW,
        ))
        .unwrap();
        block_on(leave_the_site(
            &members,
            &store(),
            member(2, "bea").id(),
            Stay,
            NOW,
        ))
        .unwrap();

        assert_eq!(members.listed_blocks(), []);
    }

    #[test]
    fn leaving_as_nobody_changes_nothing() {
        let members = site();
        let nobody = MemberId::new(Uuid::from_u128(7));

        let left = block_on(leave_the_site(&members, &store(), nobody, Stay, NOW));

        assert_eq!(left, Ok(false));
        assert_eq!(members.members(), [member(1, "José"), member(2, "bea")]);
        assert_eq!(members.sessions().len(), 3);
        assert_eq!(members.departures(), []);
    }

    #[test]
    fn a_member_who_already_left_does_not_leave_twice() {
        let members = site();
        let jose = member(1, "José");
        block_on(leave_the_site(&members, &store(), jose.id(), Stay, NOW)).unwrap();

        let again = block_on(leave_the_site(
            &members,
            &store(),
            jose.id(),
            Stay,
            NOW + Duration::minutes(1),
        ));

        assert_eq!(again, Ok(false));
        assert_eq!(
            members.departures(),
            [Departure::record(jose.id(), Stay, NOW)]
        );
    }

    /// The site, where José and bea each have an **Avatar**, and a store holding both.
    fn site_with_avatars() -> (InMemoryMembers, InMemoryStore) {
        let members = site()
            .with_avatar(member(1, "José").id(), AvatarKey::from_bits(1))
            .with_avatar(member(2, "bea").id(), AvatarKey::from_bits(2));
        let store = store();
        for bits in [1, 2] {
            let object = AvatarKey::from_bits(bits).object();
            block_on(store.put(&object, b"avatar".to_vec())).unwrap();
        }
        (members, store)
    }

    #[test]
    fn leaving_erases_the_members_avatar_and_its_object_at_once() {
        let (members, store) = site_with_avatars();

        let left = block_on(leave_the_site(
            &members,
            &store,
            member(1, "José").id(),
            Stay,
            NOW,
        ));

        assert_eq!(left, Ok(true));
        let bea = member(2, "bea").id();
        assert_eq!(members.avatars(), [(bea, AvatarKey::from_bits(2))]);
        assert_eq!(store.keys(), [AvatarKey::from_bits(2).object()]);
    }

    #[test]
    fn a_store_that_fails_to_delete_the_avatar_does_not_fail_leaving() {
        let (members, store) = site_with_avatars();
        store.fail();

        let left = block_on(leave_the_site(
            &members,
            &store,
            member(1, "José").id(),
            Stay,
            NOW,
        ));

        assert_eq!(left, Ok(true));
        assert_eq!(members.members(), [member(2, "bea")]);
    }

    #[test]
    fn a_member_who_cannot_be_erased_keeps_their_avatar() {
        let (members, store) = site_with_avatars();
        members.fail();

        let left = block_on(leave_the_site(
            &members,
            &store,
            member(1, "José").id(),
            Stay,
            NOW,
        ));

        assert_eq!(left, Err(RepositoryError));
        assert_eq!(store.keys().len(), 2);
    }

    #[test]
    fn a_member_who_cannot_be_erased_is_an_error() {
        let members = site();
        members.fail();

        let left = block_on(leave_the_site(
            &members,
            &store(),
            member(1, "José").id(),
            Stay,
            NOW,
        ));

        assert_eq!(left, Err(RepositoryError));
    }
}
