use time::OffsetDateTime;

use super::ports::{
    CleanedImage, Cleaner, CleaningRefusal, ImageRepository, NotAdded, ObjectStore, StoreError,
};
use crate::images::{ImageError, ImageKey, NewImage, image_description};
use crate::members::Member;
use crate::members::application::{MemberRepository, RepositoryError, may_write};

/// A **Member** sending the form that adds an **Image** to a **Problem**.
#[derive(Debug, Clone)]
pub struct AddImageRequest<'a> {
    /// The **Member** who sends it, logged in.
    pub member: &'a Member,
    /// The version of the **Privacy notice** in force.
    pub consent_version: u32,
    /// The public number of the **Problem** (ADR 0018).
    pub number: i64,
    /// The key the **Image** is kept under if it is added, drawn by the caller from the
    /// operating system's random source.
    pub key: ImageKey,
    /// What the **Member** typed to say what it shows.
    pub description: &'a str,
    /// The file as it arrived, or the refusal the caller already knows it for, as a file cut
    /// short on its way here is too heavy.
    pub file: Result<Vec<u8>, CleaningRefusal>,
}

/// Why an **Image** was not added. Nothing was stored and no upload was logged, but for
/// [`AddImageError::Store`] and [`AddImageError::Repository`], which may leave objects no row
/// points at for the hourly cleanup.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum AddImageError {
    /// The **Member's** consent is to an older **Privacy notice**, which they must accept again
    /// first (ADR 0014).
    #[error("the Member's consent is to an older Privacy notice")]
    ConsentNotCurrent,
    /// The **Member** is **Blocked** (ADR 0020).
    #[error("the Member is Blocked")]
    Blocked,
    /// No **Problem** the **Member** posted has the number, whoever else can see one there.
    #[error("no Problem the Member posted has that number")]
    NoProblem,
    /// The **Problem** is **Hidden**, and takes no new **Images**.
    #[error("the Problem is Hidden")]
    Hidden,
    /// The **Problem** already holds three **Images**.
    #[error("the Problem already holds three Images")]
    Full,
    /// The description breaks a rule of an **Image**.
    #[error(transparent)]
    Description(#[from] ImageError),
    /// The cleaner refused the file, for this reason.
    #[error(transparent)]
    Refused(#[from] CleaningRefusal),
    /// The store failed.
    #[error(transparent)]
    Store(#[from] StoreError),
    /// Storage of the rows failed.
    #[error(transparent)]
    Repository(#[from] RepositoryError),
}

impl From<NotAdded> for AddImageError {
    fn from(refused: NotAdded) -> Self {
        match refused {
            NotAdded::NoProblem => Self::NoProblem,
            NotAdded::Hidden => Self::Hidden,
            NotAdded::Full => Self::Full,
        }
    }
}

/// A **Member** adds an **Image** to a **Problem** they posted, at `now` (spec #281).
///
/// The checks run in this order, and the first that fails answers: the **Member's** consent is
/// to the **Privacy notice** in force; they may write, as [`may_write`] answers; the number
/// names a **Problem** they posted; it is not **Hidden**; it holds fewer than three **Images**;
/// the description keeps its rule; and the cleaner keeps the file. Only then is anything
/// written, in the order ADR 0024 fixed: the two versions are put in the store, then the row
/// and the upload's line in the log are added in one step that judges the **Problem** again
/// under its lock. When that step refuses, as when another upload took the third place
/// meanwhile, the two objects are deleted again; a store that fails to delete them leaves them
/// for the hourly cleanup.
///
/// # Errors
///
/// [`AddImageError`], naming the first check that failed, or that the store or the storage of
/// the rows failed.
pub async fn add_image<M, I, C, S>(
    members: &M,
    images: &I,
    cleaner: &C,
    store: &S,
    request: AddImageRequest<'_>,
    now: OffsetDateTime,
) -> Result<ImageKey, AddImageError>
where
    M: MemberRepository,
    I: ImageRepository,
    C: Cleaner,
    S: ObjectStore,
{
    let member = request.member;
    if !member.consent_is_current(request.consent_version) {
        return Err(AddImageError::ConsentNotCurrent);
    }
    if !may_write(members, member.id(), now).await? {
        return Err(AddImageError::Blocked);
    }
    images.may_add(request.number, member.id()).await??;
    let description = image_description(request.description)?;
    let cleaned = cleaner.clean_image(request.file?).await?;
    let key = request.key;
    let image = NewImage {
        key: key.clone(),
        description,
        width: cleaned.large.width,
        height: cleaned.large.height,
    };
    put_versions(store, &key, cleaned).await?;
    if let Err(refused) = images.add(request.number, member.id(), &image, now).await? {
        // Nothing points at them; the cleanup would find them, but there is no need to wait.
        let _ = store.delete(&key.large_object()).await;
        let _ = store.delete(&key.small_object()).await;
        return Err(refused.into());
    }
    Ok(key)
}

/// Puts both versions of an **Image** in the store, the one its page shows first.
async fn put_versions<S: ObjectStore>(
    store: &S,
    key: &ImageKey,
    cleaned: CleanedImage,
) -> Result<(), StoreError> {
    store.put(&key.large_object(), cleaned.large.bytes).await?;
    store.put(&key.small_object(), cleaned.small.bytes).await
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use pollster::block_on;
    use time::Duration;

    use super::super::fakes::{FakeCleaner, InMemoryImages, InMemoryStore, image};
    use super::*;
    use crate::images::{IMAGE_LARGE_SIDE, IMAGES_PER_PROBLEM_MAX};
    use crate::members::Block;
    use crate::members::application::fakes::{InMemoryMembers, NOW, address, member};
    use crate::reports::ReportReason;

    const IN_FORCE: u32 = 1;

    /// The key the **Image** each test adds is kept under.
    const KEY: u128 = 0xABC;

    fn ana() -> Member {
        member(1, "ana")
    }

    fn beto() -> Member {
        member(2, "beto")
    }

    fn site() -> InMemoryMembers {
        InMemoryMembers::default()
            .with_login(&address("ana"), &ana())
            .with_login(&address("beto"), &beto())
    }

    fn blocked_beto() -> InMemoryMembers {
        let block = Block::new(ReportReason::SpamOrAdvertising, None, NOW).unwrap();
        site().with_block(&address("beto"), block)
    }

    /// A moment after Beto posted, when he adds an **Image**.
    fn later() -> OffsetDateTime {
        NOW + Duration::days(1)
    }

    /// The **Problem** numbered 1, posted by Beto, holding `images` **Images**.
    fn betos_problem(images: usize) -> InMemoryImages {
        InMemoryImages::default().with_problem(1, Some(beto().id()), images)
    }

    /// `member` adding a file with a description to the **Problem** numbered 1.
    fn request(member: &Member) -> AddImageRequest<'_> {
        AddImageRequest {
            member,
            consent_version: IN_FORCE,
            number: 1,
            key: ImageKey::from_bits(KEY),
            description: "  La vereda rota ",
            file: Ok(b"a file".to_vec()),
        }
    }

    /// The pieces of the site one call of the use case touches.
    struct Upload<'a> {
        members: &'a InMemoryMembers,
        images: &'a InMemoryImages,
        cleaner: &'a FakeCleaner,
        store: &'a InMemoryStore,
    }

    impl Upload<'_> {
        fn send(&self, request: AddImageRequest<'_>) -> Result<ImageKey, AddImageError> {
            block_on(add_image(
                self.members,
                self.images,
                self.cleaner,
                self.store,
                request,
                later(),
            ))
        }
    }

    /// Sends `request` to a site of `members` and `images`, with a cleaner that keeps every file
    /// and a store that works, and answers what became of it and the store.
    fn add(
        members: &InMemoryMembers,
        images: &InMemoryImages,
        request: AddImageRequest<'_>,
    ) -> (Result<ImageKey, AddImageError>, InMemoryStore) {
        let store = InMemoryStore::default();
        let cleaner = FakeCleaner::default();
        let upload = Upload {
            members,
            images,
            cleaner: &cleaner,
            store: &store,
        };
        (upload.send(request), store)
    }

    fn assert_nothing_stored(images: &InMemoryImages, images_before: usize, store: &InMemoryStore) {
        assert_eq!(images.problem(1).images.len(), images_before);
        assert_eq!(images.problem(1).edited_at, None);
        assert_eq!(images.uploads(), []);
        assert_eq!(store.keys(), Vec::<String>::new());
    }

    #[test]
    fn the_poster_adds_an_image_whose_two_versions_are_stored_under_its_key() {
        let beto = beto();
        let images = betos_problem(0);

        let (added, store) = add(&site(), &images, request(&beto));

        let key = ImageKey::from_bits(KEY);
        assert_eq!(added, Ok(key.clone()));
        assert_eq!(store.bytes(&key.large_object()), Some(b"large".to_vec()));
        assert_eq!(store.bytes(&key.small_object()), Some(b"small".to_vec()));
        let stored = NewImage {
            key,
            description: Some("La vereda rota".to_owned()),
            width: IMAGE_LARGE_SIDE,
            height: IMAGE_LARGE_SIDE * 3 / 4,
        };
        assert_eq!(images.problem(1).images, [stored]);
        assert_eq!(images.uploads(), [(beto.id(), later())]);
    }

    #[test]
    fn adding_an_image_sets_the_edit_mark() {
        let beto = beto();
        let images = betos_problem(0);

        add(&site(), &images, request(&beto)).0.unwrap();

        assert_eq!(images.problem(1).edited_at, Some(later()));
    }

    #[test]
    fn an_empty_description_is_stored_as_none() {
        let beto = beto();
        let images = betos_problem(0);
        let typed = AddImageRequest {
            description: "   ",
            ..request(&beto)
        };

        add(&site(), &images, typed).0.unwrap();

        assert_eq!(images.problem(1).images[0].description, None);
    }

    #[test]
    fn a_description_of_201_characters_is_refused() {
        let beto = beto();
        let images = betos_problem(0);
        let long = "a".repeat(201);
        let typed = AddImageRequest {
            description: &long,
            ..request(&beto)
        };

        let (refused, store) = add(&site(), &images, typed);

        assert_eq!(
            refused,
            Err(AddImageError::Description(ImageError::DescriptionTooLong))
        );
        assert_nothing_stored(&images, 0, &store);
    }

    #[test]
    fn a_member_on_an_older_privacy_notice_is_refused_even_when_blocked() {
        let beto = beto();
        let images = betos_problem(0);
        let typed = AddImageRequest {
            consent_version: IN_FORCE + 1,
            ..request(&beto)
        };

        let (refused, store) = add(&blocked_beto(), &images, typed);

        assert_eq!(refused, Err(AddImageError::ConsentNotCurrent));
        assert_nothing_stored(&images, 0, &store);
    }

    #[test]
    fn a_blocked_poster_adds_nothing() {
        let beto = beto();
        let images = betos_problem(0);

        let (refused, store) = add(&blocked_beto(), &images, request(&beto));

        assert_eq!(refused, Err(AddImageError::Blocked));
        assert_nothing_stored(&images, 0, &store);
    }

    #[test]
    fn someone_other_than_the_poster_adds_nothing() {
        let ana = ana();
        let images = betos_problem(0);

        let (refused, store) = add(&site(), &images, request(&ana));

        assert_eq!(refused, Err(AddImageError::NoProblem));
        assert_nothing_stored(&images, 0, &store);
    }

    #[test]
    fn a_problem_posted_by_nobody_takes_no_image() {
        let beto = beto();
        let images = InMemoryImages::default().with_problem(1, None, 0);

        let (refused, _) = add(&site(), &images, request(&beto));

        assert_eq!(refused, Err(AddImageError::NoProblem));
    }

    #[test]
    fn a_number_no_problem_has_is_no_problem() {
        let beto = beto();
        let images = betos_problem(0);
        let typed = AddImageRequest {
            number: 2,
            ..request(&beto)
        };

        let (refused, _) = add(&site(), &images, typed);

        assert_eq!(refused, Err(AddImageError::NoProblem));
    }

    #[test]
    fn a_hidden_problem_takes_no_image() {
        let beto = beto();
        let images = betos_problem(0);
        images.hide(1);

        let (refused, store) = add(&site(), &images, request(&beto));

        assert_eq!(refused, Err(AddImageError::Hidden));
        assert_nothing_stored(&images, 0, &store);
    }

    #[test]
    fn a_fourth_image_is_refused_before_the_file_is_cleaned() {
        let beto = beto();
        let images = betos_problem(IMAGES_PER_PROBLEM_MAX);
        let cleaner = FakeCleaner::default();
        let store = InMemoryStore::default();
        let upload = Upload {
            members: &site(),
            images: &images,
            cleaner: &cleaner,
            store: &store,
        };

        let refused = upload.send(request(&beto));

        assert_eq!(refused, Err(AddImageError::Full));
        assert_eq!(cleaner.handed(), 0);
        assert_nothing_stored(&images, IMAGES_PER_PROBLEM_MAX, &store);
    }

    #[test]
    fn a_third_image_is_added() {
        let beto = beto();
        let images = betos_problem(IMAGES_PER_PROBLEM_MAX - 1);

        let (added, _) = add(&site(), &images, request(&beto));

        assert!(added.is_ok());
        assert_eq!(images.problem(1).images.len(), IMAGES_PER_PROBLEM_MAX);
    }

    #[test]
    fn a_refusal_by_the_cleaner_is_passed_on_by_its_reason_and_stores_nothing() {
        let beto = beto();
        for refusal in [
            CleaningRefusal::TooHeavy,
            CleaningRefusal::Unreadable,
            CleaningRefusal::Busy,
        ] {
            let images = betos_problem(0);
            let cleaner = FakeCleaner::refusing(refusal);
            let store = InMemoryStore::default();
            let upload = Upload {
                members: &site(),
                images: &images,
                cleaner: &cleaner,
                store: &store,
            };

            let refused = upload.send(request(&beto));

            assert_eq!(refused, Err(AddImageError::Refused(refusal)));
            assert_nothing_stored(&images, 0, &store);
        }
    }

    #[test]
    fn a_file_the_caller_already_refused_is_never_cleaned() {
        let beto = beto();
        let images = betos_problem(0);
        let cleaner = FakeCleaner::default();
        let store = InMemoryStore::default();
        let upload = Upload {
            members: &site(),
            images: &images,
            cleaner: &cleaner,
            store: &store,
        };
        let cut = AddImageRequest {
            file: Err(CleaningRefusal::TooHeavy),
            ..request(&beto)
        };

        let refused = upload.send(cut);

        assert_eq!(
            refused,
            Err(AddImageError::Refused(CleaningRefusal::TooHeavy))
        );
        assert_eq!(cleaner.handed(), 0);
        assert_nothing_stored(&images, 0, &store);
    }

    #[test]
    fn a_session_refusal_answers_before_a_file_cut_short() {
        let ana = ana();
        let images = betos_problem(0);
        let cut = AddImageRequest {
            file: Err(CleaningRefusal::TooHeavy),
            ..request(&ana)
        };

        let (refused, _) = add(&site(), &images, cut);

        assert_eq!(refused, Err(AddImageError::NoProblem));
    }

    #[test]
    fn the_objects_are_written_before_the_row_so_a_row_that_fails_leaves_them() {
        let beto = beto();
        let images = betos_problem(0);
        images.fail_to_add();

        let (failed, store) = add(&site(), &images, request(&beto));

        assert_eq!(failed, Err(AddImageError::Repository(RepositoryError)));
        let key = ImageKey::from_bits(KEY);
        assert_eq!(store.keys(), [key.large_object(), key.small_object()]);
        assert_eq!(images.problem(1).images, []);
        assert_eq!(images.uploads(), []);
    }

    #[test]
    fn a_store_that_fails_adds_no_row() {
        let beto = beto();
        let images = betos_problem(0);
        let store = InMemoryStore::default();
        store.fail();
        let cleaner = FakeCleaner::default();
        let upload = Upload {
            members: &site(),
            images: &images,
            cleaner: &cleaner,
            store: &store,
        };

        let failed = upload.send(request(&beto));

        assert_eq!(failed, Err(AddImageError::Store(StoreError)));
        assert_eq!(images.problem(1).images, []);
        assert_eq!(images.uploads(), []);
    }

    #[test]
    fn an_upload_that_lands_on_a_problem_filled_meanwhile_is_refused_and_its_objects_deleted() {
        let beto = beto();
        let images = betos_problem(IMAGES_PER_PROBLEM_MAX - 1);
        images.let_another_upload_land_first(image(1));

        let (refused, store) = add(&site(), &images, request(&beto));

        assert_eq!(refused, Err(AddImageError::Full));
        assert_eq!(images.problem(1).images.len(), IMAGES_PER_PROBLEM_MAX);
        assert_eq!(store.keys(), Vec::<String>::new());
        assert_eq!(images.uploads(), []);
    }

    #[test]
    fn a_repository_that_fails_is_an_error_and_cleans_nothing() {
        let beto = beto();
        let images = betos_problem(0);
        images.fail();
        let cleaner = FakeCleaner::default();
        let store = InMemoryStore::default();
        let upload = Upload {
            members: &site(),
            images: &images,
            cleaner: &cleaner,
            store: &store,
        };

        let failed = upload.send(request(&beto));

        assert_eq!(failed, Err(AddImageError::Repository(RepositoryError)));
        assert_eq!(cleaner.handed(), 0);
    }

    #[test]
    fn a_member_repository_that_fails_is_an_error() {
        let beto = beto();
        let images = betos_problem(0);
        let members = site();
        members.fail();

        let (failed, store) = add(&members, &images, request(&beto));

        assert_eq!(failed, Err(AddImageError::Repository(RepositoryError)));
        assert_nothing_stored(&images, 0, &store);
    }
}
