use time::OffsetDateTime;

use crate::images::{ImageKey, NewImage, NotAdded};
use crate::members::application::RepositoryError;
use crate::members::{AvatarKey, MemberId};
use crate::problems::{CapsInForce, PostNumber, PostingCap};

/// The store failed. The adapter has already logged why.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("the store failed")]
pub struct StoreError;

/// An object the store holds, as its list names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredObject {
    /// The key it was put under.
    pub key: String,
    /// When it was written, which the hourly cleanup measures an object's age by, so that an
    /// upload between its objects and its row is never taken for one nothing points at.
    pub written_at: OffsetDateTime,
}

/// The pictures a row points at: the **Images** of every **Problem** and of every **Solution**,
/// and the **Avatar** of every **Member**, whose objects the hourly cleanup keeps at any age.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HeldPictures {
    /// The key of every **Image** of a post of either kind, **Hidden** ones' included.
    pub images: Vec<ImageKey>,
    /// The key of every **Avatar** a **Member** has now.
    pub avatars: Vec<AvatarKey>,
}

/// How many rows [`ImageRepository::drop_pictures`] dropped.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DroppedPictures {
    /// How many **Images** of **Problems** were deleted.
    pub images_of_problems: usize,
    /// How many **Images** of **Solutions** were deleted.
    pub images_of_solutions: usize,
    /// How many **Avatar** keys were cleared.
    pub avatars: usize,
}

/// Where the bytes of every picture are kept, under a key (ADR 0024): a bucket in production, a
/// directory locally and memory in the tests.
///
/// A missing object is an outcome, never a failure: the row is the truth and the store may lag
/// it either way, an object written before its row or left behind after it.
#[expect(
    async_fn_in_trait,
    reason = "use cases are generic over the port, so the future's Send bound is resolved at each call site"
)]
pub trait ObjectStore {
    /// Stores `bytes` under `key`, replacing whatever the key held.
    async fn put(&self, key: &str, bytes: Vec<u8>) -> Result<(), StoreError>;

    /// The bytes stored under `key`, or `None` when it holds nothing.
    async fn get(&self, key: &str) -> Result<Option<Vec<u8>>, StoreError>;

    /// Deletes what `key` holds; a key that holds nothing is already as asked.
    async fn delete(&self, key: &str) -> Result<(), StoreError>;

    /// Every object the store holds, in no particular order.
    async fn list(&self) -> Result<Vec<StoredObject>, StoreError>;
}

/// Why a cleaner refused a file. Each has its own sentence on the form the file was sent from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum CleaningRefusal {
    /// It weighs more than `FILE_BYTES_MAX`, or its header claims more than `PIXELS_MAX`.
    #[error("the file is too heavy")]
    TooHeavy,
    /// Its bytes are not a JPEG, a PNG or a WebP that can be decoded, whatever it is named.
    #[error("the file is not a picture that can be read")]
    Unreadable,
    /// Too many files are already waiting to be decoded; the **Member** may try again soon.
    #[error("too many files are waiting to be cleaned")]
    Busy,
}

/// A cleaned version of a file: a JPEG with no metadata, and its size in pixels.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CleanedJpeg {
    /// The JPEG, as it is put in the store.
    pub bytes: Vec<u8>,
    /// Its width in pixels, which the page's `<img>` is given so it takes its place at once.
    pub width: u32,
    /// Its height in pixels, for the same reason.
    pub height: u32,
}

/// What is kept of a file sent as an **Image**: two versions, at most `IMAGE_LARGE_SIDE` and
/// at most `IMAGE_SMALL_SIDE` on their longest side.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CleanedImage {
    /// The version its post's page shows.
    pub large: CleanedJpeg,
    /// The version kept for lists.
    pub small: CleanedJpeg,
}

/// Turns the file a **Member** sent into the JPEGs that are kept of it (ADR 0024): decoded
/// under the limits of this crate, turned upright, flattened, scaled and encoded again, so that
/// nothing of the file but its pixels is kept.
///
/// The use case says what the file is for by the method it calls.
#[expect(
    async_fn_in_trait,
    reason = "use cases are generic over the port, so the future's Send bound is resolved at each call site"
)]
pub trait Cleaner {
    /// The two versions of an **Image** made from `file`.
    ///
    /// # Errors
    ///
    /// [`CleaningRefusal`] says why the file is not kept.
    async fn clean_image(&self, file: Vec<u8>) -> Result<CleanedImage, CleaningRefusal>;

    /// The `AVATAR_SIDE` square, taken from the centre of `file`, an **Avatar** is kept as.
    ///
    /// # Errors
    ///
    /// [`CleaningRefusal`] says why the file is not kept.
    async fn clean_avatar(&self, file: Vec<u8>) -> Result<CleanedJpeg, CleaningRefusal>;
}

/// Where the **Images** of **Problems** and of **Solutions** are kept, the rows their objects
/// hang from, and the log of the uploads the caps count. A post is named by its kind and its
/// public number (ADR 0018), and the one log counts the uploads to both kinds together.
#[expect(
    async_fn_in_trait,
    reason = "use cases are generic over the port, so the future's Send bound is resolved at each call site"
)]
pub trait ImageRepository {
    /// Whether the **Member** `member_id` may add an **Image** to `post` now, judged as
    /// [`Self::add`] judges it and locking nothing, so that a file that would be refused is
    /// never decoded nor stored.
    async fn may_add(
        &self,
        post: PostNumber,
        member_id: MemberId,
    ) -> Result<Result<(), NotAdded>, RepositoryError>;

    /// Adds `image` to `post`, as added by the **Member** `added_by` at `added_at`: its row, a
    /// row in the upload log, and the post's edit mark, as an edit sets it, in one step that
    /// locks the **Member** and the post. The checks run in this order and the first that fails
    /// answers, with nothing written: `added_by` posted it, it is not **Hidden**, and it holds
    /// fewer than `IMAGES_PER_POST_MAX` **Images**, as
    /// [`judge_adding`](crate::images::judge_adding) answers; then `caps` judge one more upload
    /// at `added_at` against the log, where the whole site counts every kind of upload, those
    /// of **Members** who left included, and the **Member** counts their **Images**, on
    /// **Problems** and on **Solutions** together. Under the locks, two uploads at once cannot
    /// make one too many for the post or the **Member**; other **Members'** uploads may step
    /// over a site-wide cap together, the overshoot ADR 0019 accepts, and then none fills it
    /// exactly and the Operator is not told.
    ///
    /// Answers the site-wide cap the upload fills, if it fills one, as
    /// [`CapsInForce::judge`] names it.
    async fn add(
        &self,
        post: PostNumber,
        added_by: MemberId,
        image: &NewImage,
        added_at: OffsetDateTime,
        caps: &CapsInForce,
    ) -> Result<Result<Option<PostingCap>, NotAdded>, RepositoryError>;

    /// Deletes the **Image** keyed `key` from `post`, if the **Member** `member_id` posted it,
    /// **Hidden** or not, and sets the post's edit mark at `deleted_at`, as an edit sets it, in
    /// one step that locks the post. The upload log keeps its row, so the **Image** still
    /// counts toward the caps. Answers whether an **Image** was deleted; with none, nothing
    /// changed.
    async fn delete(
        &self,
        post: PostNumber,
        key: &ImageKey,
        member_id: MemberId,
        deleted_at: OffsetDateTime,
    ) -> Result<bool, RepositoryError>;

    /// Deletes the **Image** keyed `key` from whichever post holds it, of either kind, whoever
    /// posted it, **Hidden** or posted by nobody, for a maintainer. The edit mark is left as it
    /// was, and the upload log keeps its row. Answers the post it was on; with none, nothing
    /// changed.
    async fn erase(&self, key: &ImageKey) -> Result<Option<PostNumber>, RepositoryError>;

    /// Every picture a row points at now.
    async fn held_pictures(&self) -> Result<HeldPictures, RepositoryError>;

    /// Deletes the row of every **Image** keyed one of `missing.images`, whichever post
    /// holds it, and clears every **Avatar** key that is one of `missing.avatars`, in one step:
    /// both or neither. As [`Self::erase`], no edit mark is set and the upload log keeps its
    /// rows. A key no row holds any more is skipped, so a picture deleted or replaced since
    /// it was read is not counted. Answers how many of each were dropped, the **Images** of each
    /// kind of post apart.
    async fn drop_pictures(
        &self,
        missing: &HeldPictures,
    ) -> Result<DroppedPictures, RepositoryError>;

    /// Deletes every row of the upload log uploaded at or before `before`.
    async fn forget_uploads_before(&self, before: OffsetDateTime) -> Result<(), RepositoryError>;
}
