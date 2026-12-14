use std::collections::BTreeSet;

use time::OffsetDateTime;

use super::ports::{HeldPictures, ImageRepository, ObjectStore, StoreError};
use crate::images::{UNHELD_OBJECT_KEPT_FOR, UPLOADS_KEPT_FOR};
use crate::members::application::RepositoryError;

/// Why the cleanup of pictures could not finish. What it left, the next run deletes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum CleanUpPicturesError {
    /// The store could not list its objects, or could not delete one of them after
    /// `deleted` others were deleted.
    #[error("the store failed after {deleted} objects were deleted")]
    Store {
        /// How many objects were deleted all the same.
        deleted: usize,
    },
    /// The rows could not be read, or the log of uploads could not be pruned.
    #[error("the repository failed")]
    Repository,
}

impl From<RepositoryError> for CleanUpPicturesError {
    fn from(RepositoryError: RepositoryError) -> Self {
        Self::Repository
    }
}

/// Deletes, as of `now`, every object of the store written more than
/// [`UNHELD_OBJECT_KEPT_FOR`] ago that no **Image** and no **Avatar** points at, then prunes
/// the log of uploads of the rows older than [`UPLOADS_KEPT_FOR`] (spec #281, "The cleanup and
/// the commands"; ADR 0024). It is what finishes a delete the store failed, an upload whose row
/// was never written, and a picture whose row a restore dropped. Answers how many objects it
/// deleted.
///
/// The log is pruned even when the store failed, as the two do not depend on each other.
///
/// The hourly cleanup runs it (ADR 0011).
///
/// # Errors
///
/// [`CleanUpPicturesError`] when the store or the repository failed, after doing what the
/// other allowed; the next run does the rest.
pub async fn clean_up_pictures<I: ImageRepository, S: ObjectStore>(
    images: &I,
    store: &S,
    now: OffsetDateTime,
) -> Result<usize, CleanUpPicturesError> {
    let deleted = delete_unheld_objects(images, store, now).await;
    images.forget_uploads_before(now - UPLOADS_KEPT_FOR).await?;
    deleted
}

async fn delete_unheld_objects<I: ImageRepository, S: ObjectStore>(
    images: &I,
    store: &S,
    now: OffsetDateTime,
) -> Result<usize, CleanUpPicturesError> {
    // The store is listed before the rows are read, so an object written meanwhile is too
    // young to be judged, whatever the rows say by then.
    let objects = store
        .list()
        .await
        .map_err(|StoreError| CleanUpPicturesError::Store { deleted: 0 })?;
    let held = held_objects(images.held_pictures().await?);
    let unheld = objects.into_iter().filter(|object| {
        now - object.written_at > UNHELD_OBJECT_KEPT_FOR && !held.contains(&object.key)
    });
    let mut deleted = 0;
    let mut failed = false;
    for object in unheld {
        // One object the store fails to delete does not keep the others.
        match store.delete(&object.key).await {
            Ok(()) => deleted += 1,
            Err(StoreError) => failed = true,
        }
    }
    if failed {
        return Err(CleanUpPicturesError::Store { deleted });
    }
    Ok(deleted)
}

/// The name of every object `held` points at.
fn held_objects(held: HeldPictures) -> BTreeSet<String> {
    let images = held
        .images
        .iter()
        .flat_map(|key| [key.large_object(), key.small_object()]);
    let avatars = held.avatars.iter().map(crate::members::AvatarKey::object);
    images.chain(avatars).collect()
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use pollster::block_on;
    use time::Duration;

    use super::super::fakes::{InMemoryImages, InMemoryStore};
    use super::*;
    use crate::images::ImageKey;
    use crate::members::AvatarKey;
    use crate::members::application::fakes::NOW;

    const LONG_AGO: Duration = Duration::days(400);

    fn written(store: InMemoryStore, key: &str, ago: Duration) -> InMemoryStore {
        store.with_object(key, NOW - ago)
    }

    #[test]
    fn an_object_no_row_points_at_is_deleted_once_it_is_more_than_an_hour_old() {
        let store = written(
            InMemoryStore::default(),
            "images/orphan/1600.jpg",
            UNHELD_OBJECT_KEPT_FOR + Duration::SECOND,
        );
        let store = written(store, "avatars/orphan.jpg", LONG_AGO);

        let deleted = block_on(clean_up_pictures(&InMemoryImages::default(), &store, NOW));

        assert_eq!(deleted, Ok(2));
        assert!(store.keys().is_empty());
    }

    #[test]
    fn an_object_no_row_points_at_is_kept_for_its_first_hour() {
        let store = written(
            InMemoryStore::default(),
            "images/upload/1600.jpg",
            UNHELD_OBJECT_KEPT_FOR,
        );
        let store = written(store, "images/upload/400.jpg", Duration::ZERO);

        let deleted = block_on(clean_up_pictures(&InMemoryImages::default(), &store, NOW));

        assert_eq!(deleted, Ok(0));
        assert_eq!(
            store.keys(),
            ["images/upload/1600.jpg", "images/upload/400.jpg"]
        );
    }

    #[test]
    fn the_objects_of_an_image_and_of_an_avatar_are_kept_at_any_age() {
        let image = ImageKey::from_bits(1);
        let avatar = AvatarKey::from_bits(2);
        let images = InMemoryImages::default()
            .with_problem(1, None, 0)
            .with_held_image(1, image.clone())
            .with_avatar(avatar.clone());
        let store = written(InMemoryStore::default(), &image.large_object(), LONG_AGO);
        let store = written(store, &image.small_object(), LONG_AGO);
        let store = written(store, &avatar.object(), LONG_AGO);
        // Another key's objects, under the names a held one's would have.
        let store = written(store, &ImageKey::from_bits(3).large_object(), LONG_AGO);
        let store = written(store, &AvatarKey::from_bits(1).object(), LONG_AGO);

        let deleted = block_on(clean_up_pictures(&images, &store, NOW));

        assert_eq!(deleted, Ok(2));
        let mut kept = vec![image.large_object(), image.small_object(), avatar.object()];
        kept.sort();
        assert_eq!(store.keys(), kept);
    }

    #[test]
    fn the_uploads_no_cap_counts_are_forgotten_and_the_rest_kept() {
        let images = InMemoryImages::default().with_uploads(
            None,
            [
                NOW - UPLOADS_KEPT_FOR - Duration::SECOND,
                NOW - UPLOADS_KEPT_FOR,
                NOW - UPLOADS_KEPT_FOR + Duration::SECOND,
                NOW,
            ],
        );

        block_on(clean_up_pictures(&images, &InMemoryStore::default(), NOW)).unwrap();

        let kept: Vec<_> = images.uploads().into_iter().map(|(_, at)| at).collect();
        assert_eq!(kept, [NOW - UPLOADS_KEPT_FOR + Duration::SECOND, NOW]);
    }

    #[test]
    fn a_store_that_fails_fails_the_cleanup_and_the_uploads_are_still_forgotten() {
        let images = InMemoryImages::default().with_uploads(None, [NOW - LONG_AGO]);
        let store = InMemoryStore::default();
        store.fail();

        let outcome = block_on(clean_up_pictures(&images, &store, NOW));

        assert_eq!(outcome, Err(CleanUpPicturesError::Store { deleted: 0 }));
        assert!(images.uploads().is_empty());
    }

    #[test]
    fn an_object_the_store_fails_to_delete_fails_the_cleanup_after_the_others_are_deleted() {
        let store = written(InMemoryStore::default(), "avatars/a.jpg", LONG_AGO);
        let store = written(store, "avatars/b.jpg", LONG_AGO);
        store.fail_to_delete("avatars/a.jpg");

        let outcome = block_on(clean_up_pictures(&InMemoryImages::default(), &store, NOW));

        assert_eq!(outcome, Err(CleanUpPicturesError::Store { deleted: 1 }));
        assert_eq!(store.keys(), ["avatars/a.jpg"]);
    }

    #[test]
    fn a_repository_that_fails_deletes_nothing_and_fails_the_cleanup() {
        let images = InMemoryImages::default();
        images.fail();
        let store = written(InMemoryStore::default(), "avatars/a.jpg", LONG_AGO);

        let outcome = block_on(clean_up_pictures(&images, &store, NOW));

        assert_eq!(outcome, Err(CleanUpPicturesError::Repository));
        assert_eq!(store.keys(), ["avatars/a.jpg"]);
    }
}
