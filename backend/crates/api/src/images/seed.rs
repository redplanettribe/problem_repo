//! The sample pictures of the local stack (spec #281, "Locally"; story 62; spec #333,
//! "Locally"), which `just seed` puts after `backend/seeds/dev.sql` with the `seed-pictures`
//! binary, so that every state of the pages that show **Images** and the **Avatar** shows
//! locally. Development only: nothing in `backend serve` calls it, and production gets no seed
//! (ADR 0007).
//!
//! Each file in `backend/seeds/pictures/` is put through the cleaner an upload goes through
//! and its objects are written to the store, then its row; no cleaned bytes are committed. As
//! `dev.sql` writes its rows straight to the tables, so does this, through
//! `infrastructure/sample_rows.rs`: it is the sample data, not a **Member's** write, so it
//! asks for no consent, sets no edit mark and logs no upload, which leaves the sample
//! **Members** as far from every cap as `dev.sql` left them.
//!
//! Every picture has a fixed key, and its **Image** is added a fixed number of minutes after
//! its post was, so seeding again, or after `just db-reset`, leaves the same rows and the same
//! objects. A row is only added where `dev.sql`'s would have been, never over the local stack's
//! own: a sample **Problem** or **Solution** that is gone or already holds three **Images**, and
//! a sample **Member** who chose their own **Avatar**, are left as they are, and the objects just
//! written for them are deleted again, so the store holds nothing no row points at.

use domain::images::ImageKey;
use domain::images::application::{
    Cleaner, CleaningRefusal, ObjectStore, StoreError, delete_objects,
};
use domain::members::AvatarKey;
use sqlx::PgPool;
use uuid::Uuid;

use super::infrastructure::{
    JpegCleaner, SampleImageRow, StoreAdapter, add_sample_image, set_sample_avatar,
};

/// The ids `dev.sql` gives the sample **Problems**, **Solution** and **Member** the pictures go on.
const PROBLEM_1: Uuid = Uuid::from_u128(0x019a_f5a0_6c00_7000_8000_0000_0000_0001);
const HIDDEN_PROBLEM_3: Uuid = Uuid::from_u128(0x019a_f5a0_6c00_7000_8000_0000_0000_0003);
const PROBLEM_4: Uuid = Uuid::from_u128(0x019a_f5a0_6c00_7000_8000_0000_0000_0004);
const SOLUTION_2: Uuid = Uuid::from_u128(0x019a_f5a0_6c00_7000_8000_0000_0000_00e2);
const VECINA: Uuid = Uuid::from_u128(0x019a_f5a0_6c00_7000_8000_0000_0000_00a1);

/// A file of `backend/seeds/pictures/`.
struct SampleFile {
    /// Its name, for the error that names a file the cleaner refused.
    name: &'static str,
    bytes: &'static [u8],
}

/// A sample **Image**: its file, its fixed key, and where `dev.sql` puts it.
struct SampleImage {
    file: SampleFile,
    key: u128,
    /// The **Problem** or the **Solution** it is on.
    post_id: Uuid,
    description: Option<&'static str>,
    /// How long after its post was posted it was added.
    minutes_after: i32,
}

/// `backend/seeds/pictures/<name>`, kept in the binary.
macro_rules! sample_file {
    ($name:literal) => {
        SampleFile {
            name: $name,
            bytes: include_bytes!(concat!("../../../../seeds/pictures/", $name)),
        }
    };
}

/// The sample **Images**: three on vecina's 1, one tall and one wide; one with a description
/// on her 4; one on her **Hidden** 3, which nobody but her sees; and two on her **Solution** 2,
/// the second with a description, which leaves her room for one more.
const SAMPLE_IMAGES: [SampleImage; 7] = [
    SampleImage {
        file: sample_file!("tall-bus-stop.jpg"),
        key: 0x5eed_0000_0000_0000_0000_0000_0000_0101,
        post_id: PROBLEM_1,
        description: None,
        minutes_after: 5,
    },
    SampleImage {
        file: sample_file!("wide-road.png"),
        key: 0x5eed_0000_0000_0000_0000_0000_0000_0102,
        post_id: PROBLEM_1,
        description: None,
        minutes_after: 6,
    },
    SampleImage {
        file: sample_file!("square-clock.webp"),
        key: 0x5eed_0000_0000_0000_0000_0000_0000_0103,
        post_id: PROBLEM_1,
        description: None,
        minutes_after: 7,
    },
    SampleImage {
        file: sample_file!("market-crates.png"),
        key: 0x5eed_0000_0000_0000_0000_0000_0000_0301,
        post_id: HIDDEN_PROBLEM_3,
        description: None,
        minutes_after: 5,
    },
    SampleImage {
        file: sample_file!("street-pothole.jpg"),
        key: 0x5eed_0000_0000_0000_0000_0000_0000_0401,
        post_id: PROBLEM_4,
        description: Some("Un bache grande en la calzada, junto a un poste de luz apagado."),
        minutes_after: 5,
    },
    SampleImage {
        file: sample_file!("map-on-phone.png"),
        key: 0x5eed_0000_0000_0000_0000_0000_0000_0e21,
        post_id: SOLUTION_2,
        description: None,
        minutes_after: 5,
    },
    SampleImage {
        file: sample_file!("map-on-laptop.png"),
        key: 0x5eed_0000_0000_0000_0000_0000_0000_0e22,
        post_id: SOLUTION_2,
        description: Some(
            "El mapa en una computadora, con la lista de líneas y dos buses en camino.",
        ),
        minutes_after: 6,
    },
];

/// The sample **Avatar**, vecina's, the **Member** to log in as. tendera and ciclista keep
/// none, so their **Public pages** read without one.
const SAMPLE_AVATAR: SampleFile = sample_file!("avatar-sun.jpg");

/// Its fixed key.
const SAMPLE_AVATAR_KEY: u128 = 0x5eed_0000_0000_0000_0000_0000_0000_00a1;

/// How many sample pictures a row points at once [`seed_pictures`] is done, whether it added
/// the row now or an earlier seed did.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SeededPictures {
    /// The sample **Images** on their **Problems** and **Solutions**.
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

impl From<StoreError> for SeedPicturesError {
    fn from(_: StoreError) -> Self {
        Self::Store
    }
}

impl SampleFile {
    /// The refusal of this file by the cleaner, as the seed reports it.
    const fn refused(&self, refusal: CleaningRefusal) -> SeedPicturesError {
        SeedPicturesError::Refused {
            file: self.name,
            refusal,
        }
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
    if seed_avatar(pool, store, cleaner).await? {
        seeded.avatars += 1;
    }
    tracing::info!(
        images = seeded.images,
        avatars = seeded.avatars,
        "the sample pictures are seeded"
    );
    Ok(seeded)
}

/// Cleans and stores `sample`, then adds its row. Answers whether its row is there now; when
/// it is not, its objects are deleted again.
async fn seed_image(
    pool: &PgPool,
    store: &StoreAdapter,
    cleaner: &JpegCleaner,
    sample: &SampleImage,
) -> Result<bool, SeedPicturesError> {
    let cleaned = cleaner
        .clean_image(sample.file.bytes.to_vec())
        .await
        .map_err(|refusal| sample.file.refused(refusal))?;
    let key = ImageKey::from_bits(sample.key);
    let row = SampleImageRow {
        key: &key,
        post_id: sample.post_id,
        description: sample.description,
        width: cleaned.large.width,
        height: cleaned.large.height,
        minutes_after: sample.minutes_after,
    };
    store.put(&key.large_object(), cleaned.large.bytes).await?;
    store.put(&key.small_object(), cleaned.small.bytes).await?;
    let held = add_sample_image(pool, &row).await?;
    if !held {
        delete_objects(store, &key).await;
    }
    Ok(held)
}

/// Cleans and stores the sample **Avatar**, then makes it vecina's. Answers whether it is hers
/// now; when it is not, its object is deleted again.
async fn seed_avatar(
    pool: &PgPool,
    store: &StoreAdapter,
    cleaner: &JpegCleaner,
) -> Result<bool, SeedPicturesError> {
    let cleaned = cleaner
        .clean_avatar(SAMPLE_AVATAR.bytes.to_vec())
        .await
        .map_err(|refusal| SAMPLE_AVATAR.refused(refusal))?;
    let key = AvatarKey::from_bits(SAMPLE_AVATAR_KEY);
    store.put(&key.object(), cleaned.bytes).await?;
    let held = set_sample_avatar(pool, VECINA, &key).await?;
    if !held {
        // A store that fails here leaves the object to the hourly cleanup, as everywhere.
        let _ = store.delete(&key.object()).await;
    }
    Ok(held)
}
