//! Handwritten in-memory fakes of the ports, for the use cases' unit tests.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;

use time::OffsetDateTime;

use super::ports::{
    CleanedImage, CleanedJpeg, Cleaner, CleaningRefusal, DroppedPictures, HeldPictures,
    ImageRepository, ObjectStore, StoreError, StoredObject,
};
use crate::images::{
    AVATAR_SIDE, IMAGE_LARGE_SIDE, IMAGE_SMALL_SIDE, ImageKey, NewImage, NotAdded, judge_adding,
};
use crate::members::application::RepositoryError;
use crate::members::{AvatarKey, MemberId};
use crate::problems::{CapsInForce, PostKind, PostNumber, PostingCap, StoredPosts};

/// A cleaner that decodes nothing: it answers fixed versions, or the refusal it was told to,
/// and counts the files it was handed.
#[derive(Default)]
pub struct FakeCleaner {
    refusal: Option<CleaningRefusal>,
    handed: Cell<usize>,
}

impl FakeCleaner {
    /// A cleaner that refuses every file for `refusal`.
    pub fn refusing(refusal: CleaningRefusal) -> Self {
        Self {
            refusal: Some(refusal),
            handed: Cell::new(0),
        }
    }

    /// How many files it was handed.
    pub fn handed(&self) -> usize {
        self.handed.get()
    }

    fn answer<T>(&self, cleaned: T) -> Result<T, CleaningRefusal> {
        self.handed.set(self.handed.get() + 1);
        self.refusal.map_or(Ok(cleaned), Err)
    }
}

/// The fake's version of a file: bytes that name it, at the given size.
pub fn cleaned_jpeg(name: &str, width: u32, height: u32) -> CleanedJpeg {
    CleanedJpeg {
        bytes: name.as_bytes().to_vec(),
        width,
        height,
    }
}

impl Cleaner for FakeCleaner {
    async fn clean_image(&self, _file: Vec<u8>) -> Result<CleanedImage, CleaningRefusal> {
        self.answer(CleanedImage {
            large: cleaned_jpeg("large", IMAGE_LARGE_SIDE, IMAGE_LARGE_SIDE * 3 / 4),
            small: cleaned_jpeg("small", IMAGE_SMALL_SIDE, IMAGE_SMALL_SIDE * 3 / 4),
        })
    }

    async fn clean_avatar(&self, _file: Vec<u8>) -> Result<CleanedJpeg, CleaningRefusal> {
        self.answer(cleaned_jpeg("avatar", AVATAR_SIDE, AVATAR_SIDE))
    }
}

/// A post of either kind as the fake of the repository keeps it.
#[derive(Debug, Clone, Default)]
pub struct KeptPost {
    pub posted_by: Option<MemberId>,
    pub hidden: bool,
    /// Its **Images**, in the order they were added.
    pub images: Vec<NewImage>,
    /// When an **Image** was last added or deleted, as the edit mark.
    pub edited_at: Option<OffsetDateTime>,
}

/// What the fake keys a post by: whether it is a **Solution**, then its number, so the
/// **Problems** come first, in number order.
type PostKey = (bool, i64);

fn key_of(post: PostNumber) -> PostKey {
    (post.kind == PostKind::Solution, post.number)
}

fn number_of((is_solution, number): PostKey) -> PostNumber {
    if is_solution {
        PostNumber::solution(number)
    } else {
        PostNumber::problem(number)
    }
}

/// The posts of both kinds and their **Images**, each kind by number, and the one log of
/// uploads, kept in memory. It can be told to fail, to fail only when adding, and that another
/// upload lands first.
#[derive(Default)]
pub struct InMemoryImages {
    posts: RefCell<BTreeMap<PostKey, KeptPost>>,
    /// Who uploaded each picture, `None` once they left, and when.
    uploads: RefCell<Vec<(Option<MemberId>, OffsetDateTime)>>,
    /// The **Avatars** **Members** have, which the cleanup asks for beside the **Images**.
    avatars: RefCell<Vec<AvatarKey>>,
    failing: Cell<bool>,
    failing_to_add: Cell<bool>,
    landing_first: RefCell<Option<NewImage>>,
}

impl InMemoryImages {
    /// Keeps a **Problem** numbered `number` posted by `posted_by`, holding `images`.
    pub fn with_problem(self, number: i64, posted_by: Option<MemberId>, images: usize) -> Self {
        self.with_post(PostNumber::problem(number), posted_by, 1000, images)
    }

    /// Keeps a **Solution** numbered `number` posted by `posted_by`, holding `images`, keyed
    /// apart from those [`Self::with_problem`] gives a **Problem**.
    pub fn with_solution(self, number: i64, posted_by: Option<MemberId>, images: usize) -> Self {
        self.with_post(PostNumber::solution(number), posted_by, 2000, images)
    }

    fn with_post(
        self,
        post: PostNumber,
        posted_by: Option<MemberId>,
        first_key: u128,
        images: usize,
    ) -> Self {
        let images = (0..images)
            .map(|seed| image(first_key + seed as u128))
            .collect();
        let kept = KeptPost {
            posted_by,
            images,
            ..KeptPost::default()
        };
        self.posts.borrow_mut().insert(key_of(post), kept);
        self
    }

    /// Logs an upload of a picture by `member`, or by a **Member** who left, at each of `at`.
    pub fn with_uploads(
        self,
        member: Option<MemberId>,
        at: impl IntoIterator<Item = OffsetDateTime>,
    ) -> Self {
        self.uploads
            .borrow_mut()
            .extend(at.into_iter().map(|at| (member, at)));
        self
    }

    /// Gives the **Problem** numbered `number` one more **Image**, keyed `key`.
    pub fn with_held_image(self, number: i64, key: ImageKey) -> Self {
        self.with_image_held_by(PostNumber::problem(number), key)
    }

    /// Gives `post` one more **Image**, keyed `key`.
    pub fn with_image_held_by(self, post: PostNumber, key: ImageKey) -> Self {
        if let Some(kept) = self.posts.borrow_mut().get_mut(&key_of(post)) {
            kept.images.push(NewImage { key, ..image(0) });
        }
        self
    }

    /// Lets a **Member** have the **Avatar** keyed `key`.
    pub fn with_avatar(self, key: AvatarKey) -> Self {
        self.avatars.borrow_mut().push(key);
        self
    }

    /// The key of every **Avatar** a **Member** has now.
    pub fn avatars(&self) -> Vec<AvatarKey> {
        self.avatars.borrow().clone()
    }

    /// The key of every **Image**, the **Problems'** first, each kind post by post in number
    /// order.
    pub fn image_keys(&self) -> Vec<ImageKey> {
        let posts = self.posts.borrow();
        let images = posts.values().flat_map(|kept| &kept.images);
        images.map(|image| image.key.clone()).collect()
    }

    /// Hides the **Problem** numbered `number`.
    pub fn hide(&self, number: i64) {
        self.hide_post(PostNumber::problem(number));
    }

    /// Hides `post`.
    pub fn hide_post(&self, post: PostNumber) {
        if let Some(kept) = self.posts.borrow_mut().get_mut(&key_of(post)) {
            kept.hidden = true;
        }
    }

    /// Makes every call fail.
    pub fn fail(&self) {
        self.failing.set(true);
    }

    /// Makes only [`ImageRepository::add`] fail, as a row that cannot be inserted.
    pub fn fail_to_add(&self) {
        self.failing_to_add.set(true);
    }

    /// Lets `image` land on the post between the check and the add, as another upload at the
    /// same moment does.
    pub fn let_another_upload_land_first(&self, image: NewImage) {
        *self.landing_first.borrow_mut() = Some(image);
    }

    /// The **Problem** numbered `number`, as kept now.
    pub fn problem(&self, number: i64) -> KeptPost {
        self.post(PostNumber::problem(number))
    }

    /// `post`, as kept now.
    pub fn post(&self, post: PostNumber) -> KeptPost {
        self.posts.borrow()[&key_of(post)].clone()
    }

    /// Who uploaded each picture the log holds, and when.
    pub fn uploads(&self) -> Vec<(Option<MemberId>, OffsetDateTime)> {
        self.uploads.borrow().clone()
    }

    /// Whether `caps` let `member_id` upload one more, as the log stands.
    fn judge_caps(
        &self,
        member_id: MemberId,
        caps: &CapsInForce,
    ) -> Result<Option<PostingCap>, NotAdded> {
        let after = caps.counted_after();
        let uploads = self.uploads.borrow();
        let counted = uploads.iter().filter(|(_, at)| *at > after);
        let across_the_site: Vec<_> = counted.clone().map(|(_, at)| *at).collect();
        let by_the_member: Vec<_> = counted
            .filter(|(by, _)| *by == Some(member_id))
            .map(|(_, at)| *at)
            .collect();
        caps.judge(StoredPosts {
            across_the_site: &across_the_site,
            by_the_member: &by_the_member,
        })
        .map_err(NotAdded::CapReached)
    }

    fn judge(&self, post: PostNumber, member_id: MemberId) -> Result<(), NotAdded> {
        let posts = self.posts.borrow();
        let kept = posts
            .get(&key_of(post))
            .filter(|kept| kept.posted_by == Some(member_id))
            .ok_or(NotAdded::NoPost)?;
        judge_adding(kept.hidden, kept.images.len())
    }
}

impl ImageRepository for InMemoryImages {
    async fn may_add(
        &self,
        post: PostNumber,
        member_id: MemberId,
    ) -> Result<Result<(), NotAdded>, RepositoryError> {
        if self.failing.get() {
            return Err(RepositoryError);
        }
        Ok(self.judge(post, member_id))
    }

    async fn add(
        &self,
        post: PostNumber,
        added_by: MemberId,
        image: &NewImage,
        added_at: OffsetDateTime,
        caps: &CapsInForce,
    ) -> Result<Result<Option<PostingCap>, NotAdded>, RepositoryError> {
        if self.failing.get() || self.failing_to_add.get() {
            return Err(RepositoryError);
        }
        if let Some(first) = self.landing_first.borrow_mut().take()
            && let Some(kept) = self.posts.borrow_mut().get_mut(&key_of(post))
        {
            kept.images.push(first);
        }
        if let Err(refused) = self.judge(post, added_by) {
            return Ok(Err(refused));
        }
        let fills_site_cap = match self.judge_caps(added_by, caps) {
            Ok(fills_site_cap) => fills_site_cap,
            Err(refused) => return Ok(Err(refused)),
        };
        if let Some(kept) = self.posts.borrow_mut().get_mut(&key_of(post)) {
            kept.images.push(image.clone());
            kept.edited_at = Some(added_at);
        }
        self.uploads.borrow_mut().push((Some(added_by), added_at));
        Ok(Ok(fills_site_cap))
    }

    async fn delete(
        &self,
        post: PostNumber,
        key: &ImageKey,
        member_id: MemberId,
        deleted_at: OffsetDateTime,
    ) -> Result<bool, RepositoryError> {
        if self.failing.get() {
            return Err(RepositoryError);
        }
        let mut posts = self.posts.borrow_mut();
        let Some(kept) = posts
            .get_mut(&key_of(post))
            .filter(|kept| kept.posted_by == Some(member_id))
        else {
            return Ok(false);
        };
        let Some(at) = kept.images.iter().position(|image| image.key == *key) else {
            return Ok(false);
        };
        kept.images.remove(at);
        kept.edited_at = Some(deleted_at);
        Ok(true)
    }

    async fn erase(&self, key: &ImageKey) -> Result<Option<PostNumber>, RepositoryError> {
        if self.failing.get() {
            return Err(RepositoryError);
        }
        for (post, kept) in self.posts.borrow_mut().iter_mut() {
            if let Some(at) = kept.images.iter().position(|image| image.key == *key) {
                kept.images.remove(at);
                return Ok(Some(number_of(*post)));
            }
        }
        Ok(None)
    }

    async fn held_pictures(&self) -> Result<HeldPictures, RepositoryError> {
        if self.failing.get() {
            return Err(RepositoryError);
        }
        Ok(HeldPictures {
            images: self.image_keys(),
            avatars: self.avatars(),
        })
    }

    async fn drop_pictures(
        &self,
        missing: &HeldPictures,
    ) -> Result<DroppedPictures, RepositoryError> {
        if self.failing.get() {
            return Err(RepositoryError);
        }
        let mut dropped = DroppedPictures::default();
        for ((is_solution, _), kept) in self.posts.borrow_mut().iter_mut() {
            let held = kept.images.len();
            kept.images
                .retain(|image| !missing.images.contains(&image.key));
            let gone = held - kept.images.len();
            if *is_solution {
                dropped.images_of_solutions += gone;
            } else {
                dropped.images_of_problems += gone;
            }
        }
        let mut avatars = self.avatars.borrow_mut();
        let held = avatars.len();
        avatars.retain(|key| !missing.avatars.contains(key));
        dropped.avatars = held - avatars.len();
        Ok(dropped)
    }

    async fn forget_uploads_before(&self, before: OffsetDateTime) -> Result<(), RepositoryError> {
        if self.failing.get() {
            return Err(RepositoryError);
        }
        self.uploads.borrow_mut().retain(|(_, at)| *at > before);
        Ok(())
    }
}

/// An **Image** whose key is written from `bits`, with no description.
pub fn image(bits: u128) -> NewImage {
    NewImage {
        key: ImageKey::from_bits(bits),
        description: None,
        width: IMAGE_LARGE_SIDE,
        height: IMAGE_LARGE_SIDE * 3 / 4,
    }
}

/// Objects kept in memory by key, with when each was written: an object put is written at
/// [`OffsetDateTime::UNIX_EPOCH`], the fakes' now. It can be told to fail, or to fail to
/// delete one key.
#[derive(Default)]
pub struct InMemoryStore {
    objects: RefCell<BTreeMap<String, (Vec<u8>, OffsetDateTime)>>,
    failing: Cell<bool>,
    failing_to_delete: RefCell<Option<String>>,
}

impl InMemoryStore {
    /// Keeps an object under `key`, written at `written_at`.
    pub fn with_object(self, key: &str, written_at: OffsetDateTime) -> Self {
        self.objects
            .borrow_mut()
            .insert(key.to_owned(), (key.as_bytes().to_vec(), written_at));
        self
    }

    /// Makes deleting `key` fail.
    pub fn fail_to_delete(&self, key: &str) {
        *self.failing_to_delete.borrow_mut() = Some(key.to_owned());
    }

    /// Makes every call fail.
    pub fn fail(&self) {
        self.failing.set(true);
    }

    /// The key of every object kept, in order.
    pub fn keys(&self) -> Vec<String> {
        self.objects.borrow().keys().cloned().collect()
    }

    /// The bytes kept under `key`.
    pub fn bytes(&self, key: &str) -> Option<Vec<u8>> {
        self.objects
            .borrow()
            .get(key)
            .map(|(bytes, _)| bytes.clone())
    }

    fn failed(&self) -> Result<(), StoreError> {
        if self.failing.get() {
            Err(StoreError)
        } else {
            Ok(())
        }
    }
}

impl ObjectStore for InMemoryStore {
    async fn put(&self, key: &str, bytes: Vec<u8>) -> Result<(), StoreError> {
        self.failed()?;
        let written_at = OffsetDateTime::UNIX_EPOCH;
        self.objects
            .borrow_mut()
            .insert(key.to_owned(), (bytes, written_at));
        Ok(())
    }

    async fn get(&self, key: &str) -> Result<Option<Vec<u8>>, StoreError> {
        self.failed()?;
        Ok(self.bytes(key))
    }

    async fn delete(&self, key: &str) -> Result<(), StoreError> {
        self.failed()?;
        if self.failing_to_delete.borrow().as_deref() == Some(key) {
            return Err(StoreError);
        }
        self.objects.borrow_mut().remove(key);
        Ok(())
    }

    async fn list(&self) -> Result<Vec<StoredObject>, StoreError> {
        self.failed()?;
        Ok(self
            .objects
            .borrow()
            .iter()
            .map(|(key, (_, written_at))| StoredObject {
                key: key.clone(),
                written_at: *written_at,
            })
            .collect())
    }
}
