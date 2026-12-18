use std::collections::BTreeSet;

use super::ports::{DroppedPictures, HeldPictures, ImageRepository, ObjectStore, StoreError};
use crate::members::application::RepositoryError;

/// Why the rows were not reconciled with the store. Nothing was dropped.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ReconcilePicturesError {
    /// The store could not list its objects, so no object can be told missing.
    #[error("the store failed")]
    Store,
    /// The store holds no object at all while rows point at pictures: more likely a store
    /// misnamed or not mounted than every picture gone, so its empty answer is taken for
    /// silence.
    #[error("the store holds nothing while rows point at pictures")]
    EmptyStore,
    /// The rows could not be read or changed.
    #[error(transparent)]
    Repository(#[from] RepositoryError),
}

/// Drops every row whose picture the store does not hold, for a maintainer after the restore
/// of a database backup (spec #281, "The cleanup and the commands"; ADR 0024): a picture
/// deleted after the dump comes back as a row with no object, and the site must never show it
/// broken. The row of an **Image**, of a **Problem** or of a **Solution**, is deleted when either
/// of its two objects is missing, and an **Avatar** key is cleared when its object is. Answers
/// how many of each it dropped.
///
/// "Missing" is the store's answer, never its silence: a store that fails drops nothing, and
/// so does one that holds no object at all while rows point at pictures.
///
/// # Errors
///
/// [`ReconcilePicturesError`] when the store or the repository failed; nothing was dropped.
pub async fn reconcile_pictures<I, S>(
    images: &I,
    store: &S,
) -> Result<DroppedPictures, ReconcilePicturesError>
where
    I: ImageRepository,
    S: ObjectStore,
{
    // The rows are read before the store is listed: a picture's objects are written before its
    // row, so a row read here already has its objects in the list, unless they were deleted
    // meanwhile with the row, which is then no longer there to drop.
    let held = images.held_pictures().await?;
    let stored: BTreeSet<String> = store
        .list()
        .await
        .map_err(|StoreError| ReconcilePicturesError::Store)?
        .into_iter()
        .map(|object| object.key)
        .collect();
    if stored.is_empty() && held != HeldPictures::default() {
        return Err(ReconcilePicturesError::EmptyStore);
    }
    let missing = HeldPictures {
        images: held
            .images
            .into_iter()
            .filter(|key| {
                !stored.contains(&key.large_object()) || !stored.contains(&key.small_object())
            })
            .collect(),
        avatars: held
            .avatars
            .into_iter()
            .filter(|key| !stored.contains(&key.object()))
            .collect(),
    };
    if missing == HeldPictures::default() {
        return Ok(DroppedPictures::default());
    }
    Ok(images.drop_pictures(&missing).await?)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use pollster::block_on;

    use super::super::fakes::{InMemoryImages, InMemoryStore};
    use super::*;
    use crate::images::ImageKey;
    use crate::members::AvatarKey;
    use crate::members::application::fakes::NOW;
    use crate::problems::PostNumber;

    fn stored(store: InMemoryStore, keys: &[String]) -> InMemoryStore {
        keys.iter()
            .fold(store, |store, key| store.with_object(key, NOW))
    }

    fn images_holding(keys: &[ImageKey]) -> InMemoryImages {
        let images = InMemoryImages::default().with_problem(1, None, 0);
        keys.iter()
            .fold(images, |images, key| images.with_held_image(1, key.clone()))
    }

    #[test]
    fn an_image_whose_objects_are_missing_is_dropped_and_one_whose_objects_are_there_is_kept() {
        let kept = ImageKey::from_bits(1);
        let gone = ImageKey::from_bits(2);
        let images = images_holding(&[kept.clone(), gone.clone()]);
        let store = stored(
            InMemoryStore::default(),
            &[kept.large_object(), kept.small_object()],
        );

        let dropped = block_on(reconcile_pictures(&images, &store));

        assert_eq!(
            dropped,
            Ok(DroppedPictures {
                images_of_problems: 1,
                ..DroppedPictures::default()
            })
        );
        assert_eq!(images.image_keys(), [kept]);
    }

    #[test]
    fn an_image_missing_either_of_its_two_objects_is_dropped() {
        let no_large = ImageKey::from_bits(1);
        let no_small = ImageKey::from_bits(2);
        let images = images_holding(&[no_large.clone(), no_small.clone()]);
        let store = stored(
            InMemoryStore::default(),
            &[no_large.small_object(), no_small.large_object()],
        );

        let dropped = block_on(reconcile_pictures(&images, &store)).unwrap();

        assert_eq!(dropped.images_of_problems, 2);
        assert!(images.image_keys().is_empty());
    }

    #[test]
    fn the_images_of_each_kind_of_post_are_dropped_and_counted_apart() {
        let [on_the_problem, kept, gone, gone_too] = [1, 2, 3, 4].map(ImageKey::from_bits);
        let solution = PostNumber::solution(1);
        let images = [&kept, &gone, &gone_too].into_iter().fold(
            images_holding(std::slice::from_ref(&on_the_problem)).with_solution(1, None, 0),
            |images, key| images.with_image_held_by(solution, key.clone()),
        );
        let store = stored(
            InMemoryStore::default(),
            &[kept.large_object(), kept.small_object()],
        );

        let dropped = block_on(reconcile_pictures(&images, &store));

        assert_eq!(
            dropped,
            Ok(DroppedPictures {
                images_of_problems: 1,
                images_of_solutions: 2,
                avatars: 0
            })
        );
        assert_eq!(images.image_keys(), [kept]);
    }

    #[test]
    fn an_avatar_whose_object_is_missing_is_cleared_and_one_whose_object_is_there_is_kept() {
        let kept = AvatarKey::from_bits(1);
        let gone = AvatarKey::from_bits(2);
        let images = InMemoryImages::default()
            .with_avatar(kept.clone())
            .with_avatar(gone);
        // Another key's objects under the names the missing one's would have do not hold it.
        let store = stored(
            InMemoryStore::default(),
            &[kept.object(), ImageKey::from_bits(2).large_object()],
        );

        let dropped = block_on(reconcile_pictures(&images, &store));

        assert_eq!(
            dropped,
            Ok(DroppedPictures {
                avatars: 1,
                ..DroppedPictures::default()
            })
        );
        assert_eq!(images.avatars(), [kept]);
    }

    #[test]
    fn with_every_object_there_nothing_is_dropped() {
        let image = ImageKey::from_bits(1);
        let avatar = AvatarKey::from_bits(1);
        let images = images_holding(std::slice::from_ref(&image)).with_avatar(avatar.clone());
        let store = stored(
            InMemoryStore::default(),
            &[image.large_object(), image.small_object(), avatar.object()],
        );

        let dropped = block_on(reconcile_pictures(&images, &store));

        assert_eq!(dropped, Ok(DroppedPictures::default()));
        assert_eq!(images.image_keys(), [image]);
        assert_eq!(images.avatars(), [avatar]);
    }

    #[test]
    fn a_store_that_fails_drops_nothing_and_fails_the_reconciling() {
        let images = images_holding(&[ImageKey::from_bits(1)]).with_avatar(AvatarKey::from_bits(1));
        let store = InMemoryStore::default();
        store.fail();

        let outcome = block_on(reconcile_pictures(&images, &store));

        assert_eq!(outcome, Err(ReconcilePicturesError::Store));
        assert_eq!(images.image_keys(), [ImageKey::from_bits(1)]);
        assert_eq!(images.avatars(), [AvatarKey::from_bits(1)]);
    }

    #[test]
    fn a_store_that_holds_nothing_while_rows_point_at_pictures_drops_nothing() {
        let images = images_holding(&[ImageKey::from_bits(1)]).with_avatar(AvatarKey::from_bits(1));

        let outcome = block_on(reconcile_pictures(&images, &InMemoryStore::default()));

        assert_eq!(outcome, Err(ReconcilePicturesError::EmptyStore));
        assert_eq!(images.image_keys(), [ImageKey::from_bits(1)]);
        assert_eq!(images.avatars(), [AvatarKey::from_bits(1)]);
    }

    #[test]
    fn with_no_rows_an_empty_store_is_nothing_to_drop() {
        let dropped = block_on(reconcile_pictures(
            &InMemoryImages::default(),
            &InMemoryStore::default(),
        ));

        assert_eq!(dropped, Ok(DroppedPictures::default()));
    }

    #[test]
    fn a_repository_that_fails_fails_the_reconciling() {
        let images = images_holding(&[ImageKey::from_bits(1)]);
        images.fail();

        let outcome = block_on(reconcile_pictures(&images, &InMemoryStore::default()));

        assert_eq!(
            outcome,
            Err(ReconcilePicturesError::Repository(RepositoryError))
        );
    }
}
