use super::avatar_object::delete_avatar_object;
use super::ports::{AvatarRepository, RepositoryError};
use crate::images::application::ObjectStore;
use crate::members::MemberId;

/// The **Member** `member_id` removes their **Avatar**, and goes back to none (spec #281, "Who
/// may do what").
///
/// Any **Member** may, a **Blocked** one too: removing only takes something of theirs off the
/// site (ADR 0020). Neither their consent nor `may_write` is asked, and nothing confirms it.
///
/// In the order ADR 0024 fixed: the key is cleared from their row first, then its object is
/// deleted; a store that fails to delete it leaves it for the hourly cleanup and fails nothing.
/// The upload log keeps the upload, so a removed **Avatar** still counts toward the caps.
///
/// Answers whether an **Avatar** was removed: `false` when they had none, as when the button
/// is pressed twice.
///
/// # Errors
///
/// [`RepositoryError`] when the key could not be cleared; the **Avatar** stays as it was.
pub async fn remove_avatar<A, S>(
    avatars: &A,
    store: &S,
    member_id: MemberId,
) -> Result<bool, RepositoryError>
where
    A: AvatarRepository,
    S: ObjectStore,
{
    let Some(key) = avatars.remove_avatar(member_id).await? else {
        return Ok(false);
    };
    delete_avatar_object(store, &key).await;
    Ok(true)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use pollster::block_on;

    use super::super::fakes::{InMemoryMembers, NOW, address, member};
    use super::*;
    use crate::images::application::fakes::InMemoryStore;
    use crate::members::{AvatarKey, Block};
    use crate::reports::ReportReason;

    fn ana() -> MemberId {
        member(1, "ana").id()
    }

    fn beto() -> MemberId {
        member(2, "beto").id()
    }

    fn key(bits: u128) -> AvatarKey {
        AvatarKey::from_bits(bits)
    }

    /// Ana and Beto, each with an **Avatar**, and the store holding both objects.
    fn site() -> (InMemoryMembers, InMemoryStore) {
        let members = InMemoryMembers::default()
            .with_login(&address("ana"), &member(1, "ana"))
            .with_login(&address("beto"), &member(2, "beto"))
            .with_avatar(ana(), key(1))
            .with_avatar(beto(), key(2));
        let store = InMemoryStore::default();
        for bits in [1, 2] {
            block_on(store.put(&key(bits).object(), b"avatar".to_vec())).unwrap();
        }
        (members, store)
    }

    #[test]
    fn a_member_removes_their_avatar_and_its_object_is_deleted() {
        let (members, store) = site();

        let removed = block_on(remove_avatar(&members, &store, ana()));

        assert_eq!(removed, Ok(true));
        assert_eq!(members.avatars(), [(beto(), key(2))]);
        assert_eq!(store.keys(), [key(2).object()]);
    }

    #[test]
    fn a_blocked_member_removes_their_avatar() {
        let (members, store) = site();
        let block = Block::new(ReportReason::SpamOrAdvertising, None, NOW).unwrap();
        let members = members.with_block(&address("ana"), block);

        let removed = block_on(remove_avatar(&members, &store, ana()));

        assert_eq!(removed, Ok(true));
        assert_eq!(store.keys(), [key(2).object()]);
    }

    #[test]
    fn removing_a_second_time_changes_nothing() {
        let (members, store) = site();
        block_on(remove_avatar(&members, &store, ana())).unwrap();

        let again = block_on(remove_avatar(&members, &store, ana()));

        assert_eq!(again, Ok(false));
        assert_eq!(members.avatars(), [(beto(), key(2))]);
    }

    #[test]
    fn a_store_that_fails_does_not_fail_the_removal() {
        let (members, store) = site();
        store.fail();

        let removed = block_on(remove_avatar(&members, &store, ana()));

        assert_eq!(removed, Ok(true));
        assert_eq!(members.avatars(), [(beto(), key(2))]);
    }

    #[test]
    fn a_repository_that_fails_keeps_the_avatar_and_its_object() {
        let (members, store) = site();
        members.fail();

        let removed = block_on(remove_avatar(&members, &store, ana()));

        assert_eq!(removed, Err(RepositoryError));
        assert_eq!(store.keys(), [key(1).object(), key(2).object()]);
    }
}
