use time::OffsetDateTime;

use super::ports::{ImageRepository, ObjectStore};
use crate::images::ImageKey;
use crate::members::MemberId;
use crate::members::application::RepositoryError;
use crate::problems::PostNumber;

/// Why an **Image** was not deleted. Nothing changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum DeleteImageError {
    /// No **Image** has the key on a post of the kind with the number that the **Member**
    /// posted: someone else's, one posted by nobody, or one already deleted, as when
    /// "Sí, eliminar" is pressed twice.
    #[error("no Image of a post the Member posted has that key")]
    NoImage,
    /// Storage of the rows failed.
    #[error(transparent)]
    Repository(#[from] RepositoryError),
}

/// The **Member** `member_id` deletes the **Image** keyed `key` from `post`, a **Problem** or a
/// **Solution**, at `now` (spec #281, "Who may do what"). There is no undo.
///
/// Only the **Member** the post is posted by may, **Hidden** or not. Neither their
/// consent to the **Privacy notice** in force nor `may_write` is asked: deleting only takes
/// content off the site, so a **Blocked** Member deletes too (ADR 0020), as they remove a
/// post. A post that is posted by nobody keeps its **Images**.
///
/// In the order ADR 0024 fixed: the row goes first, with the post's edit mark set in the
/// same step, then the two objects, as [`delete_objects`] deletes them. The upload log keeps the
/// upload, so a deleted **Image** still counts toward the caps.
///
/// # Errors
///
/// [`DeleteImageError`]: no such **Image** of the Member's, or storage of the rows failed, in
/// which case the objects are left where they were.
pub async fn delete_image<I, S>(
    images: &I,
    store: &S,
    post: PostNumber,
    key: &ImageKey,
    member_id: MemberId,
    now: OffsetDateTime,
) -> Result<(), DeleteImageError>
where
    I: ImageRepository,
    S: ObjectStore,
{
    if !images.delete(post, key, member_id, now).await? {
        return Err(DeleteImageError::NoImage);
    }
    delete_objects(store, key).await;
    Ok(())
}

/// Deletes the two objects of the **Image** keyed `key`, once nothing points at them. A store
/// that fails fails nothing here: the adapter logged why, and the hourly cleanup deletes what
/// it left (ADR 0024).
pub async fn delete_objects<S: ObjectStore>(store: &S, key: &ImageKey) {
    let _ = store.delete(&key.large_object()).await;
    let _ = store.delete(&key.small_object()).await;
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use pollster::block_on;
    use time::Duration;

    use super::super::fakes::{InMemoryImages, InMemoryStore, image};
    use super::*;
    use crate::members::application::fakes::{NOW, member};

    fn ana() -> MemberId {
        member(1, "ana").id()
    }

    fn beto() -> MemberId {
        member(2, "beto").id()
    }

    /// A day after Beto posted.
    fn later() -> OffsetDateTime {
        NOW + Duration::days(1)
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

    fn delete(
        images: &InMemoryImages,
        store: &InMemoryStore,
        member_id: MemberId,
        key: &ImageKey,
    ) -> Result<(), DeleteImageError> {
        block_on(delete_image(
            images,
            store,
            PostNumber::problem(1),
            key,
            member_id,
            later(),
        ))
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
    fn the_poster_deletes_an_image_whose_row_and_two_objects_go() {
        let (images, store) = problem_of(Some(beto()));

        let deleted = delete(&images, &store, beto(), &first_key());

        assert_eq!(deleted, Ok(()));
        assert_eq!(keys_held(&images), [second_key()]);
        assert_eq!(store.keys(), objects_of(&second_key()));
    }

    #[test]
    fn deleting_an_image_sets_the_edit_mark() {
        let (images, store) = problem_of(Some(beto()));

        delete(&images, &store, beto(), &first_key()).unwrap();

        assert_eq!(images.problem(1).edited_at, Some(later()));
    }

    #[test]
    fn a_deleted_image_still_counts_toward_the_caps() {
        let (images, store) = problem_of(Some(beto()));
        let images = images.with_uploads(Some(beto()), [NOW]);

        delete(&images, &store, beto(), &first_key()).unwrap();

        assert_eq!(images.uploads(), [(Some(beto()), NOW)]);
    }

    #[test]
    fn the_poster_deletes_from_a_hidden_problem() {
        let (images, store) = problem_of(Some(beto()));
        images.hide(1);

        let deleted = delete(&images, &store, beto(), &first_key());

        assert_eq!(deleted, Ok(()));
        assert_eq!(keys_held(&images), [second_key()]);
    }

    #[test]
    fn someone_other_than_the_poster_deletes_nothing() {
        let (images, store) = problem_of(Some(beto()));

        let refused = delete(&images, &store, ana(), &first_key());

        assert_eq!(refused, Err(DeleteImageError::NoImage));
        assert_eq!(keys_held(&images), [first_key(), second_key()]);
        assert_eq!(images.problem(1).edited_at, None);
        assert_eq!(store.keys().len(), 4);
    }

    #[test]
    fn nobody_deletes_from_a_problem_posted_by_nobody() {
        let (images, store) = problem_of(None);

        let refused = delete(&images, &store, beto(), &first_key());

        assert_eq!(refused, Err(DeleteImageError::NoImage));
        assert_eq!(keys_held(&images), [first_key(), second_key()]);
        assert_eq!(store.keys().len(), 4);
    }

    #[test]
    fn a_key_no_image_of_the_problem_has_deletes_nothing() {
        let (images, store) = problem_of(Some(beto()));
        let elsewhere = image(7).key;

        let refused = delete(&images, &store, beto(), &elsewhere);

        assert_eq!(refused, Err(DeleteImageError::NoImage));
        assert_eq!(images.problem(1).edited_at, None);
    }

    #[test]
    fn the_poster_deletes_an_image_of_their_solution_and_the_problem_of_its_number_keeps_its_own() {
        let (images, store) = problem_of(Some(beto()));
        let images = images.with_solution(1, Some(beto()), 1);
        let of_the_solution = images.post(PostNumber::solution(1)).images[0].key.clone();
        block_on(store.put(&of_the_solution.large_object(), b"large".to_vec())).unwrap();
        block_on(store.put(&of_the_solution.small_object(), b"small".to_vec())).unwrap();
        let solution = PostNumber::solution(1);

        let someone_elses = block_on(delete_image(
            &images,
            &store,
            solution,
            &of_the_solution,
            ana(),
            later(),
        ));
        let a_problems_key = block_on(delete_image(
            &images,
            &store,
            solution,
            &first_key(),
            beto(),
            later(),
        ));
        let deleted = block_on(delete_image(
            &images,
            &store,
            solution,
            &of_the_solution,
            beto(),
            later(),
        ));

        assert_eq!(someone_elses, Err(DeleteImageError::NoImage));
        assert_eq!(a_problems_key, Err(DeleteImageError::NoImage));
        assert_eq!(deleted, Ok(()));
        assert_eq!(images.post(solution).images, []);
        assert_eq!(images.post(solution).edited_at, Some(later()));
        assert_eq!(keys_held(&images), [first_key(), second_key()]);
        assert_eq!(images.problem(1).edited_at, None);
        assert_eq!(store.keys().len(), 4);
    }

    #[test]
    fn a_second_press_finds_no_image() {
        let (images, store) = problem_of(Some(beto()));
        delete(&images, &store, beto(), &first_key()).unwrap();

        let again = delete(&images, &store, beto(), &first_key());

        assert_eq!(again, Err(DeleteImageError::NoImage));
    }

    #[test]
    fn a_row_that_cannot_be_deleted_leaves_both_objects() {
        let (images, store) = problem_of(Some(beto()));
        images.fail();

        let failed = delete(&images, &store, beto(), &first_key());

        assert_eq!(failed, Err(DeleteImageError::Repository(RepositoryError)));
        assert_eq!(store.keys().len(), 4);
    }

    #[test]
    fn a_store_that_fails_does_not_fail_the_deletion_and_the_row_is_gone() {
        let (images, store) = problem_of(Some(beto()));
        store.fail();

        let deleted = delete(&images, &store, beto(), &first_key());

        assert_eq!(deleted, Ok(()));
        assert_eq!(keys_held(&images), [second_key()]);
        assert_eq!(images.problem(1).edited_at, Some(later()));
    }
}
