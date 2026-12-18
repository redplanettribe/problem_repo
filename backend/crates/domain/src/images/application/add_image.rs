use time::OffsetDateTime;

use super::delete_image::delete_objects;
use super::ports::{
    CleanedImage, Cleaner, CleaningRefusal, ImageRepository, ObjectStore, StoreError,
};
use crate::images::{
    IMAGE_UPLOAD_CAPS, ImageError, ImageKey, NewImage, NotAdded, image_description,
};
use crate::members::Member;
use crate::members::application::{
    MemberRepository, OperatorEmail, OperatorEmailSender, RepositoryError, may_write,
};
use crate::problems::{CapReached, PostNumber, PostingCap};

/// A **Member** sending the form that adds an **Image** to a **Problem** or to a **Solution**.
#[derive(Debug, Clone)]
pub struct AddImageRequest<'a> {
    /// The **Member** who sends it, logged in.
    pub member: &'a Member,
    /// The version of the **Privacy notice** in force.
    pub consent_version: u32,
    /// The post it is added to, by its kind and public number (ADR 0018).
    pub post: PostNumber,
    /// The key the **Image** is kept under if it is added, drawn by the caller from the
    /// operating system's random source.
    pub key: ImageKey,
    /// What the **Member** typed to say what it shows.
    pub description: &'a str,
    /// The file as it arrived, or the refusal the caller already knows it for, as a file cut
    /// short on its way here is too heavy.
    pub file: Result<Vec<u8>, CleaningRefusal>,
}

/// An **Image** added to a post.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageAdded {
    /// The key it is kept under.
    pub key: ImageKey,
    /// The site-wide cap its upload filled, if it filled one: uploading is closed for everyone
    /// until the window rolls over, and the **Operator** was told.
    pub fills_site_cap: Option<PostingCap>,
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
    /// No post of the kind that the **Member** posted has the number, whoever else can see one
    /// there.
    #[error("no post of that kind the Member posted has that number")]
    NoPost,
    /// The post is **Hidden**, and takes no new **Images**.
    #[error("the post is Hidden")]
    Hidden,
    /// The post already holds three **Images**.
    #[error("the post already holds three Images")]
    Full,
    /// A cap on uploads of the whole site or of the **Member** is reached (ADR 0019).
    #[error("an upload cap is reached")]
    CapReached(CapReached),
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
            NotAdded::NoPost => Self::NoPost,
            NotAdded::Hidden => Self::Hidden,
            NotAdded::Full => Self::Full,
            NotAdded::CapReached(reached) => Self::CapReached(reached),
        }
    }
}

/// A **Member** adds an **Image** to a post they posted, a **Problem** or a **Solution**, at
/// `now` (spec #281, and spec #333 for a **Solution**). This is the one way an **Image** is
/// added: the kind only says which post the number names, and every rule is the same for both.
///
/// The checks run in this order, and the first that fails answers: the **Member's** consent is
/// to the **Privacy notice** in force; they may write, as [`may_write`] answers; the number
/// names a post of the kind that they posted; it is not **Hidden**; it holds fewer than three
/// **Images**; the description keeps its rule; and the cleaner keeps the file. Only then is
/// anything written, in the order ADR 0024 fixed: the two versions are put in the store, then
/// the row and the upload's line in the log are added in one step that judges the post again
/// under its lock, then judges the caps of [`IMAGE_UPLOAD_CAPS`] against the log of uploads,
/// which counts those to **Problems** and to **Solutions** together,
/// the site-wide ones before the **Member's**, whose first day starts when they consented. The
/// caps are judged after cleaning, so a refused file never counts. When that step refuses, as
/// when another upload took the third place meanwhile or a cap is reached, the two objects are
/// deleted again; a store that fails to delete them leaves them for the hourly cleanup.
///
/// The upload that fills a site-wide cap is kept, and the **Operator** is emailed; a failed
/// email changes nothing, since the **Image** is added whether or not they hear of it.
///
/// # Errors
///
/// [`AddImageError`], naming the first check that failed, or that the store or the storage of
/// the rows failed.
pub async fn add_image<M, I, C, S, O>(
    members: &M,
    images: &I,
    cleaner: &C,
    store: &S,
    operator: &O,
    request: AddImageRequest<'_>,
    now: OffsetDateTime,
) -> Result<ImageAdded, AddImageError>
where
    M: MemberRepository,
    I: ImageRepository,
    C: Cleaner,
    S: ObjectStore,
    O: OperatorEmailSender,
{
    let member = request.member;
    if !member.consent_is_current(request.consent_version) {
        return Err(AddImageError::ConsentNotCurrent);
    }
    if !may_write(members, member.id(), now).await? {
        return Err(AddImageError::Blocked);
    }
    images.may_add(request.post, member.id()).await??;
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
    let caps = IMAGE_UPLOAD_CAPS.in_force(member.consented_at(), now);
    let fills_site_cap = match images
        .add(request.post, member.id(), &image, now, &caps)
        .await?
    {
        Ok(fills_site_cap) => fills_site_cap,
        Err(refused) => {
            // Nothing points at them; the cleanup would find them, but there is no need to wait.
            delete_objects(store, &key).await;
            return Err(refused.into());
        }
    };
    if let Some(cap) = fills_site_cap {
        // A failed email fails nothing: the sender logged why, and the Image stands.
        let _ = operator
            .tell_operator(&OperatorEmail::UploadCapFilled { cap })
            .await;
    }
    Ok(ImageAdded {
        key,
        fills_site_cap,
    })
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
    use crate::images::{IMAGE_LARGE_SIDE, IMAGE_UPLOAD_CAPS, IMAGES_PER_POST_MAX};
    use crate::members::Block;
    use crate::members::application::fakes::{
        InMemoryMembers, InMemoryOperator, NOW, address, member,
    };
    use crate::problems::Wait;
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
            post: PostNumber::problem(1),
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
        operator: &'a InMemoryOperator,
    }

    impl Upload<'_> {
        fn send(&self, request: AddImageRequest<'_>) -> Result<ImageAdded, AddImageError> {
            self.send_at(request, later())
        }

        fn send_at(
            &self,
            request: AddImageRequest<'_>,
            now: OffsetDateTime,
        ) -> Result<ImageAdded, AddImageError> {
            block_on(add_image(
                self.members,
                self.images,
                self.cleaner,
                self.store,
                self.operator,
                request,
                now,
            ))
        }
    }

    /// Sends `request` to a site of `members` and `images`, with a cleaner that keeps every file
    /// and a store that works, and answers what became of it and the store.
    fn add(
        members: &InMemoryMembers,
        images: &InMemoryImages,
        request: AddImageRequest<'_>,
    ) -> (Result<ImageAdded, AddImageError>, InMemoryStore) {
        let store = InMemoryStore::default();
        let cleaner = FakeCleaner::default();
        let upload = Upload {
            members,
            images,
            cleaner: &cleaner,
            store: &store,
            operator: &InMemoryOperator::default(),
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
        assert_eq!(added.map(|added| added.key), Ok(key.clone()));
        assert_eq!(store.bytes(&key.large_object()), Some(b"large".to_vec()));
        assert_eq!(store.bytes(&key.small_object()), Some(b"small".to_vec()));
        let stored = NewImage {
            key,
            description: Some("La vereda rota".to_owned()),
            width: IMAGE_LARGE_SIDE,
            height: IMAGE_LARGE_SIDE * 3 / 4,
        };
        assert_eq!(images.problem(1).images, [stored]);
        assert_eq!(images.uploads(), [(Some(beto.id()), later())]);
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

        assert_eq!(refused, Err(AddImageError::NoPost));
        assert_nothing_stored(&images, 0, &store);
    }

    /// The **Solution** numbered 1, posted by Beto, holding `held` **Images**, beside his
    /// **Problem** of the same number, which holds none.
    fn betos_solution(held: usize) -> InMemoryImages {
        betos_problem(0).with_solution(1, Some(beto().id()), held)
    }

    /// `member` adding the file to the **Solution** numbered 1.
    fn to_the_solution(member: &Member) -> AddImageRequest<'_> {
        AddImageRequest {
            post: PostNumber::solution(1),
            ..request(member)
        }
    }

    #[test]
    fn the_poster_adds_an_image_to_their_solution_and_not_to_the_problem_of_its_number() {
        let beto = beto();
        let images = betos_solution(0);

        let (added, store) = add(&site(), &images, to_the_solution(&beto));

        let key = ImageKey::from_bits(KEY);
        assert_eq!(added.map(|added| added.key), Ok(key.clone()));
        assert_eq!(store.keys(), [key.large_object(), key.small_object()]);
        let solution = images.post(PostNumber::solution(1));
        assert_eq!(solution.images.len(), 1);
        assert_eq!(solution.images[0].key, key);
        assert_eq!(solution.edited_at, Some(later()));
        assert_eq!(images.problem(1).images, []);
        assert_eq!(images.problem(1).edited_at, None);
    }

    #[test]
    fn a_solution_is_judged_as_a_problem_is() {
        let ana = ana();
        let beto = beto();

        let someone_elses = add(&site(), &betos_solution(0), to_the_solution(&ana)).0;
        let full = add(
            &site(),
            &betos_solution(IMAGES_PER_POST_MAX),
            to_the_solution(&beto),
        )
        .0;
        let hidden = betos_solution(0);
        hidden.hide_post(PostNumber::solution(1));
        let hidden = add(&site(), &hidden, to_the_solution(&beto)).0;
        let blocked = add(&blocked_beto(), &betos_solution(0), to_the_solution(&beto)).0;

        assert_eq!(someone_elses, Err(AddImageError::NoPost));
        assert_eq!(full, Err(AddImageError::Full));
        assert_eq!(hidden, Err(AddImageError::Hidden));
        assert_eq!(blocked, Err(AddImageError::Blocked));
    }

    #[test]
    fn a_number_only_a_problem_has_names_no_solution() {
        let beto = beto();
        let images = betos_problem(0);

        let (refused, store) = add(&site(), &images, to_the_solution(&beto));

        assert_eq!(refused, Err(AddImageError::NoPost));
        assert_nothing_stored(&images, 0, &store);
    }

    #[test]
    fn uploads_to_a_problem_and_to_a_solution_count_toward_the_one_cap_of_the_member() {
        let beto = beto();
        let members = site();
        let images = betos_solution(0)
            .with_problem(2, Some(beto.id()), 0)
            .with_problem(3, Some(beto.id()), 0)
            .with_problem(4, Some(beto.id()), 0);
        let store = InMemoryStore::default();
        let upload = Upload {
            members: &members,
            images: &images,
            cleaner: &FakeCleaner::default(),
            store: &store,
            operator: &InMemoryOperator::default(),
        };
        let now = later();
        // Nine to his Problems, three each, and a tenth to his Solution: the day is full.
        for (number, bits) in [
            (1, 1),
            (1, 2),
            (1, 3),
            (2, 4),
            (2, 5),
            (2, 6),
            (3, 7),
            (3, 8),
            (3, 9),
        ] {
            let to_a_problem = AddImageRequest {
                post: PostNumber::problem(number),
                key: ImageKey::from_bits(bits),
                ..request(&beto)
            };
            upload.send_at(to_a_problem, now).unwrap();
        }
        upload.send_at(to_the_solution(&beto), now).unwrap();

        let to_a_problem = AddImageRequest {
            post: PostNumber::problem(4),
            key: ImageKey::from_bits(11),
            ..request(&beto)
        };
        let eleventh_to_a_problem = upload.send_at(to_a_problem, now);
        let another = AddImageRequest {
            key: ImageKey::from_bits(12),
            ..to_the_solution(&beto)
        };
        let eleventh_to_the_solution = upload.send_at(another, now);

        for refused in [eleventh_to_a_problem, eleventh_to_the_solution] {
            assert!(
                matches!(
                    refused,
                    Err(AddImageError::CapReached(CapReached::PerDay(_)))
                ),
                "{refused:?}"
            );
        }
        assert_eq!(images.uploads().len(), 10);
    }

    #[test]
    fn an_upload_to_a_solution_fills_the_site_wide_cap_uploads_to_problems_counted() {
        let hourly = IMAGE_UPLOAD_CAPS.site_wide().unwrap()[0];
        let images = site_uploaded(99).with_solution(1, Some(beto().id()), 0);
        let operator = InMemoryOperator::default();
        let beto = beto();
        let store = InMemoryStore::default();
        let upload = Upload {
            members: &site(),
            images: &images,
            cleaner: &FakeCleaner::default(),
            store: &store,
            operator: &operator,
        };

        let added = upload.send_at(to_the_solution(&beto), later()).unwrap();

        assert_eq!(added.fills_site_cap, Some(hourly));
        assert_eq!(
            operator.told(),
            [OperatorEmail::UploadCapFilled { cap: hourly }]
        );
    }

    #[test]
    fn a_problem_posted_by_nobody_takes_no_image() {
        let beto = beto();
        let images = InMemoryImages::default().with_problem(1, None, 0);

        let (refused, _) = add(&site(), &images, request(&beto));

        assert_eq!(refused, Err(AddImageError::NoPost));
    }

    #[test]
    fn a_number_no_problem_has_is_no_problem() {
        let beto = beto();
        let images = betos_problem(0);
        let typed = AddImageRequest {
            post: PostNumber::problem(2),
            ..request(&beto)
        };

        let (refused, _) = add(&site(), &images, typed);

        assert_eq!(refused, Err(AddImageError::NoPost));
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
        let images = betos_problem(IMAGES_PER_POST_MAX);
        let cleaner = FakeCleaner::default();
        let store = InMemoryStore::default();
        let upload = Upload {
            members: &site(),
            images: &images,
            cleaner: &cleaner,
            store: &store,
            operator: &InMemoryOperator::default(),
        };

        let refused = upload.send(request(&beto));

        assert_eq!(refused, Err(AddImageError::Full));
        assert_eq!(cleaner.handed(), 0);
        assert_nothing_stored(&images, IMAGES_PER_POST_MAX, &store);
    }

    #[test]
    fn a_third_image_is_added() {
        let beto = beto();
        let images = betos_problem(IMAGES_PER_POST_MAX - 1);

        let (added, _) = add(&site(), &images, request(&beto));

        assert!(added.is_ok());
        assert_eq!(images.problem(1).images.len(), IMAGES_PER_POST_MAX);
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
                operator: &InMemoryOperator::default(),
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
            operator: &InMemoryOperator::default(),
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

        assert_eq!(refused, Err(AddImageError::NoPost));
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
            operator: &InMemoryOperator::default(),
        };

        let failed = upload.send(request(&beto));

        assert_eq!(failed, Err(AddImageError::Store(StoreError)));
        assert_eq!(images.problem(1).images, []);
        assert_eq!(images.uploads(), []);
    }

    #[test]
    fn an_upload_that_lands_on_a_problem_filled_meanwhile_is_refused_and_its_objects_deleted() {
        let beto = beto();
        let images = betos_problem(IMAGES_PER_POST_MAX - 1);
        images.let_another_upload_land_first(image(1));

        let (refused, store) = add(&site(), &images, request(&beto));

        assert_eq!(refused, Err(AddImageError::Full));
        assert_eq!(images.problem(1).images.len(), IMAGES_PER_POST_MAX);
        assert_eq!(store.keys(), Vec::<String>::new());
        assert_eq!(images.uploads(), []);
    }

    /// `count` moments, one a minute, the last `latest_ago` before `now`.
    fn moments(count: u32, now: OffsetDateTime, latest_ago: Duration) -> Vec<OffsetDateTime> {
        (0..count)
            .map(|n| now - latest_ago - Duration::minutes(i64::from(n)))
            .collect()
    }

    /// `count` uploads across the site by **Members** who left, one every ten seconds, the
    /// last just before [`later`]: they still count.
    fn site_uploaded(count: u32) -> InMemoryImages {
        let at = (0..count).map(|n| later() - Duration::seconds(10 * i64::from(n) + 1));
        betos_problem(0).with_uploads(None, at)
    }

    /// Beto's **Problem**, holding no **Image**, and a log in which Beto uploaded `count`
    /// pictures in the hour before `now`.
    fn beto_uploaded(count: u32, now: OffsetDateTime) -> InMemoryImages {
        betos_problem(0).with_uploads(Some(beto().id()), moments(count, now, Duration::minutes(1)))
    }

    /// Sends Beto's upload at `now` and answers what became of it, the store and what the
    /// **Operator** was told.
    fn add_at(
        images: &InMemoryImages,
        operator: &InMemoryOperator,
        now: OffsetDateTime,
    ) -> (Result<ImageAdded, AddImageError>, InMemoryStore) {
        let beto = beto();
        let store = InMemoryStore::default();
        let upload = Upload {
            members: &site(),
            images,
            cleaner: &FakeCleaner::default(),
            store: &store,
            operator,
        };
        (upload.send_at(request(&beto), now), store)
    }

    fn assert_capped_and_nothing_kept(
        added: &Result<ImageAdded, AddImageError>,
        images: &InMemoryImages,
        uploads_before: usize,
        store: &InMemoryStore,
    ) {
        assert!(
            matches!(added, Err(AddImageError::CapReached(_))),
            "{added:?}"
        );
        assert_eq!(images.problem(1).images, []);
        assert_eq!(images.problem(1).edited_at, None);
        assert_eq!(images.uploads().len(), uploads_before);
        assert_eq!(store.keys(), Vec::<String>::new());
    }

    #[test]
    fn a_member_adds_a_tenth_image_of_a_day() {
        let images = beto_uploaded(9, later());

        let (added, _) = add_at(&images, &InMemoryOperator::default(), later());

        assert!(added.is_ok(), "{added:?}");
        assert_eq!(images.uploads().len(), 10);
    }

    #[test]
    fn an_eleventh_image_of_a_day_is_refused_with_the_wait_and_nothing_is_kept() {
        let images = betos_problem(0)
            .with_uploads(Some(beto().id()), moments(10, later(), Duration::hours(1)));

        let (refused, store) = add_at(&images, &InMemoryOperator::default(), later());

        // The newest of the ten, an hour old, leaves the day in 23 hours.
        assert_eq!(
            refused,
            Err(AddImageError::CapReached(CapReached::PerDay(Wait::Hours(
                23
            ))))
        );
        assert_capped_and_nothing_kept(&refused, &images, 10, &store);
    }

    #[test]
    fn a_member_adds_a_third_image_on_their_first_day() {
        let first_day = NOW + Duration::hours(2);
        let images = beto_uploaded(2, first_day);

        let (added, _) = add_at(&images, &InMemoryOperator::default(), first_day);

        assert!(added.is_ok(), "{added:?}");
    }

    #[test]
    fn a_fourth_image_on_the_first_day_is_refused_and_nothing_is_kept() {
        let first_day = NOW + Duration::hours(2);
        let images = beto_uploaded(3, first_day);

        let (refused, store) = add_at(&images, &InMemoryOperator::default(), first_day);

        assert!(
            matches!(
                refused,
                Err(AddImageError::CapReached(CapReached::FirstDay(_)))
            ),
            "{refused:?}"
        );
        assert_capped_and_nothing_kept(&refused, &images, 3, &store);
    }

    #[test]
    fn the_first_days_number_holds_on_the_first_day_only() {
        let images = beto_uploaded(3, later());

        let (added, _) = add_at(&images, &InMemoryOperator::default(), later());

        assert!(added.is_ok(), "{added:?}");
    }

    #[test]
    fn the_upload_that_fills_the_hourly_site_wide_cap_is_kept_and_tells_the_operator_once() {
        let hourly = IMAGE_UPLOAD_CAPS.site_wide().unwrap()[0];
        let images = site_uploaded(99);
        let operator = InMemoryOperator::default();

        let (added, store) = add_at(&images, &operator, later());

        let added = added.unwrap();
        assert_eq!(added.fills_site_cap, Some(hourly));
        assert_eq!(store.keys().len(), 2);
        assert_eq!(
            operator.told(),
            [OperatorEmail::UploadCapFilled { cap: hourly }]
        );
    }

    #[test]
    fn the_upload_after_the_site_wide_cap_filled_is_refused_and_tells_nobody() {
        let images = site_uploaded(100);
        let operator = InMemoryOperator::default();

        let (refused, store) = add_at(&images, &operator, later());

        assert!(
            matches!(
                refused,
                Err(AddImageError::CapReached(CapReached::SiteWide(_)))
            ),
            "{refused:?}"
        );
        assert_capped_and_nothing_kept(&refused, &images, 100, &store);
        assert_eq!(operator.told(), []);
    }

    #[test]
    fn the_upload_that_fills_the_daily_site_wide_cap_tells_the_operator_of_it() {
        let daily = IMAGE_UPLOAD_CAPS.site_wide().unwrap()[1];
        // Spread over the day, so the hour holds few.
        let spread = (0..299)
            .map(|n| later() - Duration::hours(2) - Duration::minutes(n * 4))
            .collect::<Vec<_>>();
        let images = betos_problem(0).with_uploads(None, spread);
        let operator = InMemoryOperator::default();

        let (added, _) = add_at(&images, &operator, later());

        assert_eq!(added.unwrap().fills_site_cap, Some(daily));
        assert_eq!(
            operator.told(),
            [OperatorEmail::UploadCapFilled { cap: daily }]
        );
    }

    #[test]
    fn an_email_to_the_operator_that_fails_does_not_fail_the_upload() {
        let images = site_uploaded(99);
        let operator = InMemoryOperator::default();
        operator.fail();

        let (added, _) = add_at(&images, &operator, later());

        assert!(added.unwrap().fills_site_cap.is_some());
        assert_eq!(images.problem(1).images.len(), 1);
    }

    #[test]
    fn a_file_the_cleaner_refused_does_not_count_toward_the_day() {
        let beto = beto();
        let images = beto_uploaded(9, later());
        let cut_short = AddImageRequest {
            file: Err(CleaningRefusal::TooHeavy),
            ..request(&beto)
        };
        let store = InMemoryStore::default();
        let upload = Upload {
            members: &site(),
            images: &images,
            cleaner: &FakeCleaner::refusing(CleaningRefusal::Unreadable),
            store: &store,
            operator: &InMemoryOperator::default(),
        };
        upload.send(cut_short).unwrap_err();
        upload.send(request(&beto)).unwrap_err();

        let (added, _) = add_at(&images, &InMemoryOperator::default(), later());

        assert!(added.is_ok(), "{added:?}");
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
            operator: &InMemoryOperator::default(),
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
