//! The sample pictures of the local stack (spec #281, "Locally"; story 62), which `just seed`
//! puts after `backend/seeds/dev.sql` with the `seed-pictures` binary, so that every state of
//! the pages that show **Images** and the **Avatar** shows locally. Development only: nothing
//! in `backend serve` calls it, and production gets no seed (ADR 0007).
//!
//! Each file in `backend/seeds/pictures/` is put through the cleaner an upload goes through
//! and its objects are written to the store, then its row; no cleaned bytes are committed. As
//! `dev.sql` writes its rows straight to the tables, so does this: it is the sample data, not
//! a **Member's** write, so it asks for no consent, sets no edit mark and logs no upload,
//! which leaves the sample **Members** as far from every cap as `dev.sql` left them.
//!
//! Every picture has a fixed key, and its **Image** is added a fixed number of minutes after
//! its **Problem** was posted, so seeding again, or after `just db-reset`, leaves the same rows
//! and the same objects. A row is only added where `dev.sql`'s would have been, never over the
//! local stack's own: a sample **Problem** that is gone or already holds three **Images**, and
//! a sample **Member** who chose their own **Avatar**, are left as they are, and the objects
//! just written for them are deleted again, so the store holds nothing no row points at.

use domain::images::application::{Cleaner, CleaningRefusal, ObjectStore, delete_objects};
use domain::images::{IMAGES_PER_PROBLEM_MAX, ImageKey};
use domain::members::AvatarKey;
use sqlx::PgPool;
use uuid::Uuid;

use super::infrastructure::{JpegCleaner, StoreAdapter};

/// A sample **Image**: a file of `backend/seeds/pictures/`, and where `dev.sql` puts it.
struct SampleImage {
    /// The file's name, for the error that names a file the cleaner refused.
    file: &'static str,
    bytes: &'static [u8],
    key: u128,
    /// The id `dev.sql` gives the **Problem** it is on.
    problem_id: u128,
    description: Option<&'static str>,
    /// How long after its **Problem** was posted it was added, which orders a Problem's
    /// **Images**.
    minutes_after: i32,
}

/// The sample **Images**: three on vecina's 1, one tall and one wide; one with a description
/// on her 4; and one on her **Hidden** 3, which nobody but her sees.
const SAMPLE_IMAGES: [SampleImage; 5] = [
    SampleImage {
        file: "tall-bus-stop.jpg",
        bytes: include_bytes!("../../../../seeds/pictures/tall-bus-stop.jpg"),
        key: 0x5eed_0000_0000_0000_0000_0000_0000_0101,
        problem_id: 0x019a_f5a0_6c00_7000_8000_0000_0000_0001,
        description: None,
        minutes_after: 5,
    },
    SampleImage {
        file: "wide-road.png",
        bytes: include_bytes!("../../../../seeds/pictures/wide-road.png"),
        key: 0x5eed_0000_0000_0000_0000_0000_0000_0102,
        problem_id: 0x019a_f5a0_6c00_7000_8000_0000_0000_0001,
        description: None,
        minutes_after: 6,
    },
    SampleImage {
        file: "square-clock.webp",
        bytes: include_bytes!("../../../../seeds/pictures/square-clock.webp"),
        key: 0x5eed_0000_0000_0000_0000_0000_0000_0103,
        problem_id: 0x019a_f5a0_6c00_7000_8000_0000_0000_0001,
        description: None,
        minutes_after: 7,
    },
    SampleImage {
        file: "market-crates.png",
        bytes: include_bytes!("../../../../seeds/pictures/market-crates.png"),
        key: 0x5eed_0000_0000_0000_0000_0000_0000_0301,
        problem_id: 0x019a_f5a0_6c00_7000_8000_0000_0000_0003,
        description: None,
        minutes_after: 5,
    },
    SampleImage {
        file: "street-pothole.jpg",
        bytes: include_bytes!("../../../../seeds/pictures/street-pothole.jpg"),
        key: 0x5eed_0000_0000_0000_0000_0000_0000_0401,
        problem_id: 0x019a_f5a0_6c00_7000_8000_0000_0000_0004,
        description: Some("Un bache grande en la calzada, junto a un poste de luz apagado."),
        minutes_after: 5,
    },
];

/// The sample **Avatar**: vecina's, the **Member** to log in as. tendera and ciclista keep
/// none, so their **Public pages** show the state without one.
const SAMPLE_AVATAR: SampleAvatar = SampleAvatar {
    file: "avatar-sun.jpg",
    bytes: include_bytes!("../../../../seeds/pictures/avatar-sun.jpg"),
    key: 0x5eed_0000_0000_0000_0000_0000_0000_00a1,
    member_id: 0x019a_f5a0_6c00_7000_8000_0000_0000_00a1,
};

/// A sample **Avatar**: a file of `backend/seeds/pictures/`, and whose it is.
struct SampleAvatar {
    file: &'static str,
    bytes: &'static [u8],
    key: u128,
    /// The id `dev.sql` gives the **Member**.
    member_id: u128,
}

/// How many sample pictures a row points at once [`seed_pictures`] is done, whether it added
/// the row now or an earlier seed did.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SeededPictures {
    /// The sample **Images** on their **Problems**.
    pub images: usize,
    /// The sample **Avatars** on their **Members**.
    pub avatars: usize,
}

/// Why [`seed_pictures`] stopped. What it seeded before stays: seeding again finishes it.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SeedPicturesError {
    /// The cleaner refused one of the files kept in the repository.
    #[error("the cleaner refused the sample picture `{file}`: {refusal}")]
    Refused {
        file: &'static str,
        refusal: CleaningRefusal,
    },
    /// The store failed; why is already in the log.
    #[error("the store failed")]
    Store,
    /// The database refused.
    #[error("the database refused: {0}")]
    Database(String),
}

impl From<sqlx::Error> for SeedPicturesError {
    fn from(error: sqlx::Error) -> Self {
        Self::Database(error.to_string())
    }
}

/// Puts the sample pictures into `store` and their rows into the database `dev.sql` seeded,
/// each file cleaned by `cleaner` as an upload is. Logs how many are held, and answers it.
///
/// # Errors
///
/// [`SeedPicturesError`] when the cleaner refuses a file, or the store or the database fails.
pub async fn seed_pictures(
    pool: &PgPool,
    store: &StoreAdapter,
    cleaner: &JpegCleaner,
) -> Result<SeededPictures, SeedPicturesError> {
    let mut seeded = SeededPictures::default();
    for sample in &SAMPLE_IMAGES {
        if seed_image(pool, store, cleaner, sample).await? {
            seeded.images += 1;
        }
    }
    if seed_avatar(pool, store, cleaner, &SAMPLE_AVATAR).await? {
        seeded.avatars += 1;
    }
    tracing::info!(
        images = seeded.images,
        avatars = seeded.avatars,
        "the sample pictures are seeded"
    );
    Ok(seeded)
}

/// Cleans and stores `sample`, then adds its row unless its **Problem** is gone or full.
/// Answers whether its row is there now; when it is not, its objects are deleted again.
async fn seed_image(
    pool: &PgPool,
    store: &StoreAdapter,
    cleaner: &JpegCleaner,
    sample: &SampleImage,
) -> Result<bool, SeedPicturesError> {
    let cleaned = cleaner
        .clean_image(sample.bytes.to_vec())
        .await
        .map_err(|refusal| SeedPicturesError::Refused {
            file: sample.file,
            refusal,
        })?;
    let key = ImageKey::from_bits(sample.key);
    let (width, height) = (cleaned.large.width, cleaned.large.height);
    store
        .put(&key.large_object(), cleaned.large.bytes)
        .await
        .map_err(|_| SeedPicturesError::Store)?;
    store
        .put(&key.small_object(), cleaned.small.bytes)
        .await
        .map_err(|_| SeedPicturesError::Store)?;
    let problem_id = Uuid::from_u128(sample.problem_id);
    sqlx::query!(
        "INSERT INTO problem_images (key, problem_id, description, width, height, added_at)
         SELECT $1, id, $3, $4, $5, created_at + make_interval(mins => $6)
         FROM problems
         WHERE id = $2
           AND (SELECT count(*) FROM problem_images WHERE problem_id = $2) < $7
         ON CONFLICT (key) DO NOTHING",
        key.as_str(),
        problem_id,
        sample.description,
        i64::from(width),
        i64::from(height),
        sample.minutes_after,
        i64::try_from(IMAGES_PER_PROBLEM_MAX).unwrap_or(i64::MAX),
    )
    .execute(pool)
    .await?;
    let held = sqlx::query_scalar!(
        r#"SELECT EXISTS (
               SELECT 1 FROM problem_images WHERE key = $1 AND problem_id = $2
           ) AS "held!""#,
        key.as_str(),
        problem_id,
    )
    .fetch_one(pool)
    .await?;
    if !held {
        delete_objects(store, &key).await;
    }
    Ok(held)
}

/// Cleans and stores `sample`, then sets it as its **Member's** **Avatar** unless they have
/// one. Answers whether it is theirs now; when it is not, its object is deleted again.
async fn seed_avatar(
    pool: &PgPool,
    store: &StoreAdapter,
    cleaner: &JpegCleaner,
    sample: &SampleAvatar,
) -> Result<bool, SeedPicturesError> {
    let cleaned = cleaner
        .clean_avatar(sample.bytes.to_vec())
        .await
        .map_err(|refusal| SeedPicturesError::Refused {
            file: sample.file,
            refusal,
        })?;
    let key = AvatarKey::from_bits(sample.key);
    store
        .put(&key.object(), cleaned.bytes)
        .await
        .map_err(|_| SeedPicturesError::Store)?;
    let member_id = Uuid::from_u128(sample.member_id);
    sqlx::query!(
        "UPDATE members SET avatar_key = $1 WHERE id = $2 AND avatar_key IS NULL",
        key.as_str(),
        member_id,
    )
    .execute(pool)
    .await?;
    let held = sqlx::query_scalar!(
        r#"SELECT EXISTS (
               SELECT 1 FROM members WHERE id = $2 AND avatar_key = $1
           ) AS "held!""#,
        key.as_str(),
        member_id,
    )
    .fetch_one(pool)
    .await?;
    if !held {
        // A store that fails here leaves the object to the hourly cleanup, as everywhere.
        let _ = store.delete(&key.object()).await;
    }
    Ok(held)
}
