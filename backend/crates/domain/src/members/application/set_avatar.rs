use time::OffsetDateTime;

use super::may_write::may_write;
use super::ports::{
    AvatarRepository, MemberRepository, NotSet, OperatorEmail, OperatorEmailSender, RepositoryError,
};
use crate::images::AVATAR_CHANGE_CAPS;
use crate::images::application::{Cleaner, CleaningRefusal, ObjectStore, StoreError};
use crate::members::{AvatarKey, Member};
use crate::problems::{CapReached, PostingCap};

/// A **Member** sending the form that sets their **Avatar**.
#[derive(Debug, Clone)]
pub struct SetAvatarRequest<'a> {
    /// The **Member** who sends it, logged in.
    pub member: &'a Member,
    /// The version of the **Privacy notice** in force.
    pub consent_version: u32,
    /// The key the **Avatar** is kept under if it is set, drawn by the caller from the
    /// operating system's random source: a new **Avatar** is always a new key.
    pub key: AvatarKey,
    /// The file as it arrived, or the refusal the caller already knows it for, as a file cut
    /// short on its way here is too heavy.
    pub file: Result<Vec<u8>, CleaningRefusal>,
}

/// An **Avatar** set on a **Member**.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AvatarSet {
    /// The key it is kept under.
    pub key: AvatarKey,
    /// The site-wide cap its upload filled, if it filled one: uploading is closed for everyone
    /// until the window rolls over, and the **Operator** was told.
    pub fills_site_cap: Option<PostingCap>,
}

/// Why an **Avatar** was not set. Nothing was stored and no upload was logged, but for
/// [`SetAvatarError::Store`] and [`SetAvatarError::Repository`], which may leave an object no
/// row points at for the hourly cleanup.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum SetAvatarError {
    /// The **Member's** consent is to an older **Privacy notice**, which they must accept again
    /// first (ADR 0014).
    #[error("the Member's consent is to an older Privacy notice")]
    ConsentNotCurrent,
    /// The **Member** is **Blocked** (ADR 0020): they may remove their **Avatar**, not set one.
    #[error("the Member is Blocked")]
    Blocked,
    /// The **Member** is no longer there, as when they left the site from another device.
    #[error("the Member is no longer there")]
    NoMember,
    /// A cap on uploads of the whole site or of the **Member** is reached (ADR 0019).
    #[error("an upload cap is reached")]
    CapReached(CapReached),
    /// The cleaner refused the file, for this reason.
    #[error(transparent)]
    Refused(#[from] CleaningRefusal),
    /// The store failed.
    #[error(transparent)]
    Store(#[from] StoreError),
    /// Storage of the row failed.
    #[error(transparent)]
    Repository(#[from] RepositoryError),
}

impl From<NotSet> for SetAvatarError {
    fn from(refused: NotSet) -> Self {
        match refused {
            NotSet::NoMember => Self::NoMember,
            NotSet::CapReached(reached) => Self::CapReached(reached),
        }
    }
}

/// A **Member** sets their **Avatar**, in place of the one they had, at `now` (spec #281).
///
/// The checks run in this order, and the first that fails answers: the **Member's** consent is
/// to the **Privacy notice** in force; they may write, as [`may_write`] answers; and the cleaner
/// keeps the file, as the one `AVATAR_SIDE` square taken from its centre. Only then is anything
/// written, in the order ADR 0024 fixed: the object is put in the store under the new key, then
/// the key is set on the Member's row and the upload logged in one step that judges the caps of
/// [`AVATAR_CHANGE_CAPS`] against the log of uploads, the site-wide ones before the Member's.
/// The caps are judged after cleaning, so a refused file never counts. When that step refuses,
/// the new object is deleted again; once it is stored, the object of the **Avatar** it replaced
/// is deleted. A store that fails to delete either leaves it for the hourly cleanup.
///
/// The upload that fills a site-wide cap is kept, and the **Operator** is emailed; a failed
/// email changes nothing.
///
/// # Errors
///
/// [`SetAvatarError`], naming the first check that failed, or that the store or the storage of
/// the row failed.
pub async fn set_avatar<M, A, C, S, O>(
    members: &M,
    avatars: &A,
    cleaner: &C,
    store: &S,
    operator: &O,
    request: SetAvatarRequest<'_>,
    now: OffsetDateTime,
) -> Result<AvatarSet, SetAvatarError>
where
    M: MemberRepository,
    A: AvatarRepository,
    C: Cleaner,
    S: ObjectStore,
    O: OperatorEmailSender,
{
    let member = request.member;
    if !member.consent_is_current(request.consent_version) {
        return Err(SetAvatarError::ConsentNotCurrent);
    }
    if !may_write(members, member.id(), now).await? {
        return Err(SetAvatarError::Blocked);
    }
    let cleaned = cleaner.clean_avatar(request.file?).await?;
    let key = request.key;
    store.put(&key.object(), cleaned.bytes).await?;
    let caps = AVATAR_CHANGE_CAPS.in_force(member.consented_at(), now);
    let replaced = match avatars.set_avatar(member.id(), &key, now, &caps).await? {
        Ok(replaced) => replaced,
        Err(refused) => {
            // Nothing points at it; the cleanup would find it, but there is no need to wait.
            delete_object(store, &key).await;
            return Err(refused.into());
        }
    };
    if let Some(previous) = &replaced.previous {
        delete_object(store, previous).await;
    }
    if let Some(cap) = replaced.fills_site_cap {
        // A failed email fails nothing: the sender logged why, and the Avatar stands.
        let _ = operator
            .tell_operator(&OperatorEmail::UploadCapFilled { cap })
            .await;
    }
    Ok(AvatarSet {
        key,
        fills_site_cap: replaced.fills_site_cap,
    })
}

/// Deletes the object of the **Avatar** keyed `key`, once nothing points at it. A store that
/// fails fails nothing here: the adapter logged why, and the hourly cleanup deletes what it
/// left (ADR 0024).
pub(super) async fn delete_object<S: ObjectStore>(store: &S, key: &AvatarKey) {
    let _ = store.delete(&key.object()).await;
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use pollster::block_on;
    use time::Duration;

    use super::super::fakes::{InMemoryMembers, InMemoryOperator, NOW, address, member};
    use super::*;
    use crate::images::application::fakes::{FakeCleaner, InMemoryStore};
    use crate::members::{Block, MemberId};
    use crate::problems::Wait;
    use crate::reports::ReportReason;

    const IN_FORCE: u32 = 1;

    /// The key of the **Avatar** each test sets.
    const KEY: u128 = 0xABC;

    /// The key of the **Avatar** Ana had before.
    const OLD: u128 = 0xDEF;

    fn ana() -> Member {
        member(1, "ana")
    }

    fn site() -> InMemoryMembers {
        InMemoryMembers::default().with_login(&address("ana"), &ana())
    }

    /// A moment after Ana's first day, when she sets an **Avatar**.
    fn later() -> OffsetDateTime {
        NOW + Duration::days(2)
    }

    /// `member` setting a file as their **Avatar** under [`KEY`].
    fn request(member: &Member) -> SetAvatarRequest<'_> {
        SetAvatarRequest {
            member,
            consent_version: IN_FORCE,
            key: AvatarKey::from_bits(KEY),
            file: Ok(b"a file".to_vec()),
        }
    }

    /// The pieces of the site one call of the use case touches.
    struct Change<'a> {
        members: &'a InMemoryMembers,
        cleaner: &'a FakeCleaner,
        store: &'a InMemoryStore,
        operator: &'a InMemoryOperator,
    }

    impl Change<'_> {
        fn send_at(
            &self,
            request: SetAvatarRequest<'_>,
            now: OffsetDateTime,
        ) -> Result<AvatarSet, SetAvatarError> {
            block_on(set_avatar(
                self.members,
                self.members,
                self.cleaner,
                self.store,
                self.operator,
                request,
                now,
            ))
        }
    }

    /// Sends `request` to a site of `members`, with a cleaner that keeps every file and a store
    /// that holds `stored`, and answers what became of it and the store.
    fn set(
        members: &InMemoryMembers,
        stored: &[AvatarKey],
        request: SetAvatarRequest<'_>,
    ) -> (Result<AvatarSet, SetAvatarError>, InMemoryStore) {
        let store = InMemoryStore::default();
        for key in stored {
            block_on(store.put(&key.object(), b"old".to_vec())).unwrap();
        }
        let change = Change {
            members,
            cleaner: &FakeCleaner::default(),
            store: &store,
            operator: &InMemoryOperator::default(),
        };
        (change.send_at(request, later()), store)
    }

    fn assert_nothing_stored(members: &InMemoryMembers, store: &InMemoryStore) {
        assert_eq!(members.avatars(), []);
        assert_eq!(members.avatar_uploads(), []);
        assert_eq!(store.keys(), Vec::<String>::new());
    }

    #[test]
    fn a_member_sets_an_avatar_kept_as_one_object_under_its_key() {
        let ana = ana();
        let members = site();

        let (set, store) = set(&members, &[], request(&ana));

        let key = AvatarKey::from_bits(KEY);
        assert_eq!(set.map(|set| set.key), Ok(key.clone()));
        assert_eq!(store.keys(), [key.object()]);
        assert_eq!(store.bytes(&key.object()), Some(b"avatar".to_vec()));
        assert_eq!(members.avatars(), [(ana.id(), key)]);
        assert_eq!(members.avatar_uploads(), [(Some(ana.id()), later())]);
    }

    #[test]
    fn a_new_avatar_replaces_the_old_one_whose_object_is_deleted() {
        let ana = ana();
        let old = AvatarKey::from_bits(OLD);
        let members = site().with_avatar(ana.id(), old.clone());

        let (set, store) = set(&members, &[old], request(&ana));

        let key = AvatarKey::from_bits(KEY);
        assert!(set.is_ok());
        assert_eq!(members.avatars(), [(ana.id(), key.clone())]);
        assert_eq!(store.keys(), [key.object()]);
    }

    #[test]
    fn a_store_that_fails_to_delete_the_old_object_does_not_fail_the_change() {
        let ana = ana();
        let old = AvatarKey::from_bits(OLD);
        let members = site().with_avatar(ana.id(), old);
        let store = FailingDeletes::default();

        let set = block_on(set_avatar(
            &members,
            &members,
            &FakeCleaner::default(),
            &store,
            &InMemoryOperator::default(),
            request(&ana),
            later(),
        ));

        assert!(set.is_ok());
        assert_eq!(members.avatars(), [(ana.id(), AvatarKey::from_bits(KEY))]);
    }

    #[test]
    fn a_member_whose_consent_is_to_an_older_notice_sets_nothing() {
        let ana = ana();
        let members = site();
        let older = SetAvatarRequest {
            consent_version: IN_FORCE + 1,
            ..request(&ana)
        };

        let (set, store) = set(&members, &[], older);

        assert_eq!(set, Err(SetAvatarError::ConsentNotCurrent));
        assert_nothing_stored(&members, &store);
    }

    #[test]
    fn a_blocked_member_sets_nothing_and_keeps_the_avatar_they_had() {
        let ana = ana();
        let old = AvatarKey::from_bits(OLD);
        let block = Block::new(ReportReason::SpamOrAdvertising, None, NOW).unwrap();
        let members = site()
            .with_block(&address("ana"), block)
            .with_avatar(ana.id(), old.clone());

        let (set, store) = set(&members, std::slice::from_ref(&old), request(&ana));

        assert_eq!(set, Err(SetAvatarError::Blocked));
        assert_eq!(members.avatars(), [(ana.id(), old.clone())]);
        assert_eq!(store.keys(), [old.object()]);
        assert_eq!(members.avatar_uploads(), []);
    }

    #[test]
    fn a_file_the_cleaner_refuses_is_passed_on_and_counts_nothing() {
        let ana = ana();
        for refusal in [
            CleaningRefusal::TooHeavy,
            CleaningRefusal::Unreadable,
            CleaningRefusal::Busy,
        ] {
            let members = site();
            let store = InMemoryStore::default();
            let change = Change {
                members: &members,
                cleaner: &FakeCleaner::refusing(refusal),
                store: &store,
                operator: &InMemoryOperator::default(),
            };

            let set = change.send_at(request(&ana), later());

            assert_eq!(set, Err(SetAvatarError::Refused(refusal)));
            assert_nothing_stored(&members, &store);
        }
    }

    #[test]
    fn a_file_cut_short_on_its_way_is_too_heavy_and_never_cleaned() {
        let ana = ana();
        let members = site();
        let cleaner = FakeCleaner::default();
        let store = InMemoryStore::default();
        let change = Change {
            members: &members,
            cleaner: &cleaner,
            store: &store,
            operator: &InMemoryOperator::default(),
        };
        let cut = SetAvatarRequest {
            file: Err(CleaningRefusal::TooHeavy),
            ..request(&ana)
        };

        let set = change.send_at(cut, later());

        assert_eq!(set, Err(SetAvatarError::Refused(CleaningRefusal::TooHeavy)));
        assert_eq!(cleaner.handed(), 0);
        assert_nothing_stored(&members, &store);
    }

    /// `count` moments, a minute apart, ending an hour before [`later`].
    fn earlier_today(count: usize) -> Vec<OffsetDateTime> {
        (0..count)
            .map(|minute| later() - Duration::hours(1) - Duration::minutes(minute as i64))
            .collect()
    }

    #[test]
    fn the_third_avatar_change_of_a_day_is_set_and_the_fourth_is_refused_with_its_wait() {
        let ana = ana();
        let two = site().with_avatar_uploads(Some(ana.id()), earlier_today(2));
        let three = site().with_avatar_uploads(Some(ana.id()), earlier_today(3));

        let (third, _) = set(&two, &[], request(&ana));
        let (fourth, store) = set(&three, &[], request(&ana));

        assert!(third.is_ok());
        // The earliest of the three, an hour and two minutes ago, leaves the day in 22 hours
        // and 58 minutes, rounded up.
        assert_eq!(
            fourth,
            Err(SetAvatarError::CapReached(CapReached::PerDay(Wait::Hours(
                23
            ))))
        );
        assert_eq!(three.avatars(), []);
        assert_eq!(three.avatar_uploads().len(), 3);
        assert_eq!(store.keys(), Vec::<String>::new());
    }

    #[test]
    fn three_changes_on_the_first_day_too() {
        let ana = ana();
        let first_day = NOW + Duration::hours(5);
        let at = (0..3).map(|minute| NOW + Duration::minutes(minute));
        let members = site().with_avatar_uploads(Some(ana.id()), at);
        let change = Change {
            members: &members,
            cleaner: &FakeCleaner::default(),
            store: &InMemoryStore::default(),
            operator: &InMemoryOperator::default(),
        };

        let fourth = change.send_at(request(&ana), first_day);

        assert!(matches!(
            fourth,
            Err(SetAvatarError::CapReached(CapReached::FirstDay(_)))
        ));
    }

    #[test]
    fn a_members_images_and_other_members_avatars_do_not_count_toward_their_changes() {
        let ana = ana();
        let beto = MemberId::new(uuid::Uuid::from_u128(2));
        let members = site()
            .with_image_uploads(earlier_today(10))
            .with_avatar_uploads(Some(beto), earlier_today(3));

        let (set, _) = set(&members, &[], request(&ana));

        assert!(set.is_ok());
    }

    #[test]
    fn the_avatar_that_fills_the_sites_hourly_cap_is_set_and_tells_the_operator_once() {
        let ana = ana();
        let members = site()
            .with_image_uploads(minutes_ago(60))
            .with_avatar_uploads(None, minutes_ago(39));
        let operator = InMemoryOperator::default();
        let store = InMemoryStore::default();
        let change = Change {
            members: &members,
            cleaner: &FakeCleaner::default(),
            store: &store,
            operator: &operator,
        };

        let filling = change.send_at(request(&ana), later());
        let next = change.send_at(
            SetAvatarRequest {
                key: AvatarKey::from_bits(KEY + 1),
                ..request(&ana)
            },
            later(),
        );

        let hourly = AVATAR_CHANGE_CAPS.site_wide()[0];
        assert_eq!(filling.unwrap().fills_site_cap, Some(hourly));
        assert!(matches!(
            next,
            Err(SetAvatarError::CapReached(CapReached::SiteWide(_)))
        ));
        assert_eq!(
            operator.told(),
            [OperatorEmail::UploadCapFilled { cap: hourly }]
        );
        assert_eq!(store.keys(), [AvatarKey::from_bits(KEY).object()]);
    }

    /// `count` moments within the half hour before [`later`].
    fn minutes_ago(count: usize) -> Vec<OffsetDateTime> {
        (0..count)
            .map(|second| later() - Duration::minutes(30) + Duration::seconds(second as i64))
            .collect()
    }

    #[test]
    fn a_failed_email_to_the_operator_changes_nothing() {
        let ana = ana();
        let members = site()
            .with_image_uploads(minutes_ago(60))
            .with_avatar_uploads(None, minutes_ago(39));
        let operator = InMemoryOperator::default();
        operator.fail();
        let change = Change {
            members: &members,
            cleaner: &FakeCleaner::default(),
            store: &InMemoryStore::default(),
            operator: &operator,
        };

        let set = change.send_at(request(&ana), later());

        assert!(set.is_ok());
    }

    #[test]
    fn a_member_who_left_meanwhile_sets_nothing_and_their_object_is_deleted_again() {
        let ana = ana();
        let members = InMemoryMembers::default();

        let (set, store) = set(&members, &[], request(&ana));

        assert_eq!(set, Err(SetAvatarError::NoMember));
        assert_nothing_stored(&members, &store);
    }

    #[test]
    fn a_store_that_fails_sets_nothing() {
        let ana = ana();
        let members = site();
        let store = InMemoryStore::default();
        store.fail();
        let change = Change {
            members: &members,
            cleaner: &FakeCleaner::default(),
            store: &store,
            operator: &InMemoryOperator::default(),
        };

        let set = change.send_at(request(&ana), later());

        assert_eq!(set, Err(SetAvatarError::Store(StoreError)));
        assert_eq!(members.avatars(), []);
        assert_eq!(members.avatar_uploads(), []);
    }

    #[test]
    fn a_row_that_cannot_be_set_leaves_the_new_object_for_the_cleanup() {
        let ana = ana();
        let members = site();
        members.fail_to_set_avatar();

        let (set, store) = set(&members, &[], request(&ana));

        assert_eq!(set, Err(SetAvatarError::Repository(RepositoryError)));
        assert_eq!(store.keys(), [AvatarKey::from_bits(KEY).object()]);
        assert_eq!(members.avatar_uploads(), []);
    }

    /// A store that keeps what is put and fails every delete.
    #[derive(Default)]
    struct FailingDeletes(InMemoryStore);

    impl ObjectStore for FailingDeletes {
        async fn put(&self, key: &str, bytes: Vec<u8>) -> Result<(), StoreError> {
            self.0.put(key, bytes).await
        }

        async fn get(&self, key: &str) -> Result<Option<Vec<u8>>, StoreError> {
            self.0.get(key).await
        }

        async fn delete(&self, _key: &str) -> Result<(), StoreError> {
            Err(StoreError)
        }

        async fn list(&self) -> Result<Vec<crate::images::application::StoredObject>, StoreError> {
            self.0.list().await
        }
    }
}
