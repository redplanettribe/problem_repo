use super::delete_image::delete_objects;
use super::ports::{ImageRepository, ObjectStore};
use crate::images::ImageKey;
use crate::members::application::RepositoryError;
use crate::problems::PostNumber;

/// Why a maintainer erased no **Image**. Nothing changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum EraseImageError {
    /// No **Image** has the key: it never existed, or it is already gone.
    #[error("no Image has that key")]
    NoImage,
    /// Storage of the rows failed.
    #[error(transparent)]
    Repository(#[from] RepositoryError),
}

/// A maintainer erases the **Image** keyed `key`, answering a **Report** about it without
/// removing the **Problem** or the **Solution** it hangs from (spec #281, "The cleanup and the
/// commands"; spec #333, "Commands"). There is no undo.
///
/// Whoever posted it, and whether it is **Hidden** or posted by nobody: a maintainer is no
/// **Member**, and nothing is asked of them. The post's edit mark is not set, as the poster did
/// not edit.
///
/// In the order ADR 0024 fixed: the row goes first, then the two objects, as
/// [`delete_objects`] deletes them. The upload log keeps the upload.
///
/// Answers the post the **Image** was on, its kind and its number, for the log.
///
/// # Errors
///
/// [`EraseImageError`]: no **Image** has the key, or storage of the rows failed, in which case
/// the objects are left where they were.
pub async fn erase_image<I, S>(
    images: &I,
    store: &S,
    key: &ImageKey,
) -> Result<PostNumber, EraseImageError>
where
    I: ImageRepository,
    S: ObjectStore,
{
    let post = images.erase(key).await?.ok_or(EraseImageError::NoImage)?;
    delete_objects(store, key).await;
    Ok(post)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use pollster::block_on;

    use super::super::fakes::{InMemoryImages, InMemoryStore, image};
    use super::*;
    use crate::members::MemberId;
    use crate::members::application::fakes::{NOW, member};

    fn beto() -> MemberId {
        member(2, "beto").id()
    }

    /// The key of the first of the **Images** the fake keeps on a **Problem**.
    fn first_key() -> ImageKey {
        image(1000).key
    }

    fn second_key() -> ImageKey {
        image(1001).key
    }

    /// The **Problem** numbered 1, posted by `posted_by`, holding two **Images**, and a store
    /// that holds both objects of each.
    fn problem_of(posted_by: Option<MemberId>) -> (InMemoryImages, InMemoryStore) {
        let images = InMemoryImages::default().with_problem(1, posted_by, 2);
        let store = InMemoryStore::default();
        for key in [first_key(), second_key()] {
            block_on(store.put(&key.large_object(), b"large".to_vec())).unwrap();
            block_on(store.put(&key.small_object(), b"small".to_vec())).unwrap();
        }
        (images, store)
    }

    fn erase(
        images: &InMemoryImages,
        store: &InMemoryStore,
        key: &ImageKey,
    ) -> Result<PostNumber, EraseImageError> {
        block_on(erase_image(images, store, key))
    }

    fn keys_held(images: &InMemoryImages) -> Vec<ImageKey> {
        images
            .problem(1)
            .images
            .into_iter()
            .map(|image| image.key)
            .collect()
    }

    fn objects_of(key: &ImageKey) -> Vec<String> {
        // The store lists its keys in order, and "1600" sorts before "400".
        vec![key.large_object(), key.small_object()]
    }

    #[test]
    fn a_maintainer_erases_an_image_whose_row_and_two_objects_go() {
        let (images, store) = problem_of(Some(beto()));

        let erased = erase(&images, &store, &first_key());

        assert_eq!(erased, Ok(PostNumber::problem(1)));
        assert_eq!(keys_held(&images), [second_key()]);
        assert_eq!(store.keys(), objects_of(&second_key()));
    }

    #[test]
    fn it_answers_which_problem_the_image_was_on() {
        let (images, store) = problem_of(Some(beto()));
        let other = image(7).key;
        let images = images
            .with_problem(5, Some(beto()), 0)
            .with_held_image(5, other.clone());

        let erased = erase(&images, &store, &other);

        assert_eq!(erased, Ok(PostNumber::problem(5)));
        assert_eq!(images.problem(5).images, []);
        assert_eq!(keys_held(&images), [first_key(), second_key()]);
    }

    #[test]
    fn an_image_of_a_solution_is_erased_and_the_problem_of_its_number_keeps_its_own() {
        let (images, store) = problem_of(Some(beto()));
        let images = images.with_solution(1, Some(beto()), 1);
        let solution = PostNumber::solution(1);
        images.hide_post(solution);
        let of_the_solution = images.post(solution).images[0].key.clone();
        for object in objects_of(&of_the_solution) {
            block_on(store.put(&object, b"jpeg".to_vec())).unwrap();
        }

        let erased = erase(&images, &store, &of_the_solution);

        assert_eq!(erased, Ok(solution));
        let kept = images.post(solution);
        assert_eq!(kept.images, []);
        assert_eq!(kept.edited_at, None);
        assert_eq!(keys_held(&images), [first_key(), second_key()]);
        let mut left = [objects_of(&first_key()), objects_of(&second_key())].concat();
        left.sort();
        assert_eq!(store.keys(), left);
    }

    #[test]
    fn erasing_an_image_leaves_the_edit_mark_as_it_was() {
        let (images, store) = problem_of(Some(beto()));

        erase(&images, &store, &first_key()).unwrap();

        assert_eq!(images.problem(1).edited_at, None);
    }

    #[test]
    fn an_erased_image_still_counts_toward_the_caps() {
        let (images, store) = problem_of(Some(beto()));
        let images = images.with_uploads(Some(beto()), [NOW]);

        erase(&images, &store, &first_key()).unwrap();

        assert_eq!(images.uploads(), [(Some(beto()), NOW)]);
    }

    #[test]
    fn a_maintainer_erases_an_image_of_a_hidden_problem() {
        let (images, store) = problem_of(Some(beto()));
        images.hide(1);

        let erased = erase(&images, &store, &first_key());

        assert_eq!(erased, Ok(PostNumber::problem(1)));
        assert_eq!(keys_held(&images), [second_key()]);
        assert_eq!(store.keys(), objects_of(&second_key()));
    }

    #[test]
    fn a_maintainer_erases_an_image_of_a_problem_posted_by_nobody() {
        let (images, store) = problem_of(None);

        let erased = erase(&images, &store, &first_key());

        assert_eq!(erased, Ok(PostNumber::problem(1)));
        assert_eq!(keys_held(&images), [second_key()]);
        assert_eq!(store.keys(), objects_of(&second_key()));
    }

    #[test]
    fn a_key_no_image_has_erases_nothing() {
        let (images, store) = problem_of(Some(beto()));

        let refused = erase(&images, &store, &image(7).key);

        assert_eq!(refused, Err(EraseImageError::NoImage));
        assert_eq!(keys_held(&images), [first_key(), second_key()]);
        assert_eq!(store.keys().len(), 4);
    }

    #[test]
    fn erasing_a_second_time_finds_no_image() {
        let (images, store) = problem_of(Some(beto()));
        erase(&images, &store, &first_key()).unwrap();

        let again = erase(&images, &store, &first_key());

        assert_eq!(again, Err(EraseImageError::NoImage));
    }

    #[test]
    fn a_row_that_cannot_be_erased_leaves_both_objects() {
        let (images, store) = problem_of(Some(beto()));
        images.fail();

        let failed = erase(&images, &store, &first_key());

        assert_eq!(failed, Err(EraseImageError::Repository(RepositoryError)));
        assert_eq!(store.keys().len(), 4);
    }

    #[test]
    fn a_store_that_fails_does_not_fail_the_erasure_and_the_row_is_gone() {
        let (images, store) = problem_of(Some(beto()));
        store.fail();

        let erased = erase(&images, &store, &first_key());

        assert_eq!(erased, Ok(PostNumber::problem(1)));
        assert_eq!(keys_held(&images), [second_key()]);
    }
}
