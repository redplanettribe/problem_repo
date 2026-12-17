use domain::images::ImageKey;
use domain::images::application::{
    DroppedPictures, EraseImageError, ReconcilePicturesError, erase_image, reconcile_pictures,
};
use domain::problems::PostNumber;
use sqlx::PgPool;

use super::infrastructure::{PgImageRepository, StoreAdapter};

/// What `backend image remove` was given cannot be read. The command reads it before it
/// connects to anything, so nothing changed.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum UnreadableImageCommand {
    /// `--key` was not an **Image's** key as its address writes it.
    #[error(
        "`{0}` is not an Image's key; give the 32 letters and digits its address shows after \
         /images/"
    )]
    NotAKey(String),
}

/// What `backend image remove --key <key>` asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageToRemove(ImageKey);

impl ImageToRemove {
    /// Reads the key the command was given, as the **Image's** address shows it.
    ///
    /// # Errors
    ///
    /// [`UnreadableImageCommand::NotAKey`] for anything but 32 lowercase hexadecimal digits.
    pub fn read(key: &str) -> Result<Self, UnreadableImageCommand> {
        ImageKey::parse(key)
            .map(Self)
            .ok_or_else(|| UnreadableImageCommand::NotAKey(key.to_owned()))
    }

    /// The key, as the **Image's** address shows it.
    #[must_use]
    pub fn key(&self) -> &str {
        self.0.as_str()
    }
}

/// Why `backend image remove` changed nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ImageCommandError {
    /// No **Image** has the key: it never existed, or it is already gone.
    #[error("no Image has that key; nothing changed")]
    NoImage,
    /// The database refused; why is already in the log, and the **Image** is as it was.
    #[error("the database refused; the Image is as it was")]
    Failed,
}

/// Erases `image` now, for a maintainer answering a **Report** about it without removing its
/// **Problem** or its **Solution** (specs #281 and #333): whoever posted it, **Hidden** or
/// posted by nobody, and without setting its edit mark. Its row goes, then its objects, from
/// `store`; a store that fails leaves them to the hourly cleanup.
///
/// Logs the kind and the number of the post, and the key, which is what a **Report** or a
/// maintainer's browser shows, and nothing the **Image** shows. Answers the post.
///
/// # Errors
///
/// [`ImageCommandError`] when no **Image** has the key or the database refused.
pub async fn remove_image_by_key(
    pool: &PgPool,
    store: &StoreAdapter,
    image: &ImageToRemove,
) -> Result<PostNumber, ImageCommandError> {
    let post = erase_image(&PgImageRepository::new(pool), store, &image.0)
        .await
        .map_err(|error| match error {
            EraseImageError::NoImage => ImageCommandError::NoImage,
            EraseImageError::Repository(_) => ImageCommandError::Failed,
        })?;
    tracing::info!(
        kind = post.kind.name(),
        number = post.number,
        key = image.key(),
        "a maintainer erased an Image"
    );
    Ok(post)
}

/// Why `backend image reconcile` dropped nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ReconcileCommandError {
    /// The store could not be listed, so no picture can be told missing; why is in the log.
    #[error("the store failed; nothing was dropped")]
    Store,
    /// The store holds no object at all while rows point at pictures, which a store misnamed
    /// or not mounted answers too.
    #[error(
        "the store holds no picture at all while rows point at some; check IMAGE_STORE and its \
         variables; nothing was dropped"
    )]
    EmptyStore,
    /// The database refused; why is already in the log, and the rows are as they were.
    #[error("the database refused; nothing was dropped")]
    Failed,
}

/// Drops every row whose picture `store` does not hold, for a maintainer after the restore of
/// a database backup, once the leaves and the removals are applied again (spec #281, "The
/// cleanup and the commands"; ADR 0024): the row of an **Image** missing either of its two
/// objects is deleted, and an **Avatar** key whose object is missing is cleared, so the site
/// never shows a broken picture. No edit mark is set, and the upload log keeps its rows.
///
/// Logs how many of each it dropped, the **Images** of **Problems** and of **Solutions** also
/// apart, and nothing of whose they were. Answers the same.
///
/// # Errors
///
/// [`ReconcileCommandError`] when the store or the database failed, or the store holds nothing
/// while rows point at pictures; nothing was dropped.
pub async fn reconcile_images(
    pool: &PgPool,
    store: &StoreAdapter,
) -> Result<DroppedPictures, ReconcileCommandError> {
    let dropped = reconcile_pictures(&PgImageRepository::new(pool), store)
        .await
        .map_err(|error| match error {
            ReconcilePicturesError::Store => ReconcileCommandError::Store,
            ReconcilePicturesError::EmptyStore => ReconcileCommandError::EmptyStore,
            ReconcilePicturesError::Repository(_) => ReconcileCommandError::Failed,
        })?;
    tracing::info!(
        images_dropped = dropped.images_of_problems + dropped.images_of_solutions,
        images_of_problems = dropped.images_of_problems,
        images_of_solutions = dropped.images_of_solutions,
        avatars_cleared = dropped.avatars,
        "the rows whose picture is missing are dropped"
    );
    Ok(dropped)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    #[test]
    fn the_key_an_address_shows_is_read() {
        let key = "0123456789abcdef0123456789abcdef";

        assert_eq!(ImageToRemove::read(key).unwrap().key(), key);
    }

    #[test]
    fn anything_but_a_key_is_refused_by_name() {
        for written in [
            "",
            "0123456789ABCDEF0123456789ABCDEF",
            "0123456789abcdef0123456789abcde",
            "0123456789abcdef0123456789abcdef/1600.jpg",
            "../avatars/0123456789abcdef0123456789abcd",
        ] {
            assert_eq!(
                ImageToRemove::read(written),
                Err(UnreadableImageCommand::NotAKey(written.to_owned())),
                "{written}"
            );
        }
    }
}
