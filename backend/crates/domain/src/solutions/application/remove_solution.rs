use time::OffsetDateTime;

use super::ports::{RemovedSolution, SolutionRemoving, SolutionRepository};
use crate::images::application::{ObjectStore, delete_objects};
use crate::members::application::RepositoryError;
use crate::problems::Remover;

/// What became of a removal that was not refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SolutionRemoved {
    /// The **Solution** was erased, and this went with it.
    Removed(RemovedSolution),
    /// The **Member** removing had already removed it, as when "Sí, eliminar" is pressed
    /// twice; nothing changed.
    AlreadyRemoved,
}

/// Why a **Solution** was not removed. Nothing changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum RemoveSolutionError {
    /// No **Solution** this remover may remove has the number: to a **Member**, someone else's
    /// Solution, one posted by nobody, or one whose record has forgotten them is no Solution.
    #[error("no Solution this remover may remove has that number")]
    NoSolution,
    /// The **Member** left the site while removing.
    #[error("the Member left the site")]
    NoMember,
    /// Storage failed.
    #[error(transparent)]
    Repository(#[from] RepositoryError),
}

/// `remover` erases the **Solution** numbered `number` at `now` (spec #333, ADR 0022): its
/// content, its **Votes**, the **Comments** under it, whoever posted them, which each leave a
/// record of their own, every statement that it addresses a **Problem**, whoever made it, and
/// its **Reports** are deleted at once, and a record with no content is left, as
/// [`RemovalRecord::new`](crate::problems::RemovalRecord::new) builds it. Its address answers like
/// a number never assigned from then on (ADR 0018), and its **Repository** may be posted again at
/// once, as a new **Solution**.
///
/// Its **Images** go with it, as a **Problem's** do with theirs: their rows in the same step,
/// then, once it is done, their objects, as [`delete_objects`] deletes them, so a store that
/// fails fails nothing and leaves them to the hourly cleanup.
///
/// The **Member** it is **posted by** removes it whatever it addresses, **Hidden** or not. As for
/// a **Problem**, neither their consent to the **Privacy notice** in force nor `may_write` is
/// asked: removing only takes content off the site, so a **Blocked** Member and one on an older
/// consent both remove (ADR 0020). A maintainer removes any **Solution**, for a reason.
///
/// # Errors
///
/// [`RemoveSolutionError`]: no **Solution** this remover may remove has the number, the Member
/// left the site meanwhile, or storage failed.
pub async fn remove_solution<S: SolutionRepository, O: ObjectStore>(
    solutions: &S,
    store: &O,
    number: i64,
    remover: Remover,
    now: OffsetDateTime,
) -> Result<SolutionRemoved, RemoveSolutionError> {
    match solutions.remove(number, remover, now).await? {
        SolutionRemoving::Removed(removed) => {
            for key in &removed.images {
                delete_objects(store, key).await;
            }
            Ok(SolutionRemoved::Removed(removed))
        }
        SolutionRemoving::AlreadyRemoved => Ok(SolutionRemoved::AlreadyRemoved),
        SolutionRemoving::NoSolution => Err(RemoveSolutionError::NoSolution),
        SolutionRemoving::NoMember => Err(RemoveSolutionError::NoMember),
    }
}

#[cfg(test)]
mod tests {
    //! A **Blocked** poster and one on an older consent are not set up here: the use case is
    //! handed neither the **Members** nor the consent, so neither can refuse a removal. The
    //! router tests remove as both.

    #![allow(clippy::unwrap_used)]

    use pollster::block_on;
    use time::Duration;

    use super::super::fakes::{InMemorySolutions, a_solution_by};
    use super::super::ports::SolutionPosting;
    use super::super::ports::SolutionVoteRepository as _;
    use super::*;
    use crate::images::ImageKey;
    use crate::images::application::fakes::InMemoryStore;
    use crate::members::MemberId;
    use crate::members::application::fakes::{NOW, member};
    use crate::problems::{NewTagCap, PostKind, PostingCaps, RemovalRecord};
    use crate::reports::ReportReason;

    fn ana() -> MemberId {
        member(1, "ana").id()
    }

    fn beto() -> MemberId {
        member(2, "beto").id()
    }

    /// Ana's **Solution**, numbered 1, which she said an hour ago addresses the **Problem**
    /// numbered 7.
    fn anas_solution() -> InMemorySolutions {
        InMemorySolutions::default()
            .with_solution(a_solution_by(ana(), NOW - Duration::hours(1)), 7)
    }

    fn remove(
        solutions: &InMemorySolutions,
        remover: Remover,
    ) -> Result<SolutionRemoved, RemoveSolutionError> {
        remove_with(solutions, &InMemoryStore::default(), remover)
    }

    fn remove_with(
        solutions: &InMemorySolutions,
        store: &InMemoryStore,
        remover: Remover,
    ) -> Result<SolutionRemoved, RemoveSolutionError> {
        block_on(remove_solution(solutions, store, 1, remover, NOW))
    }

    /// The key of an **Image**, written from `bits`.
    fn key(bits: u128) -> ImageKey {
        ImageKey::from_bits(bits)
    }

    /// Ana's **Solution** with the **Images** keyed 1 and 2, and a store holding the two objects
    /// of each and those of the **Image** keyed 3, which is another post's.
    fn solution_with_images() -> (InMemorySolutions, InMemoryStore) {
        let solutions = anas_solution().with_image(key(1)).with_image(key(2));
        let store = InMemoryStore::default();
        for bits in 1..=3 {
            block_on(store.put(&key(bits).large_object(), b"large".to_vec())).unwrap();
            block_on(store.put(&key(bits).small_object(), b"small".to_vec())).unwrap();
        }
        (solutions, store)
    }

    /// The two objects of the **Image** keyed 3, in the store's order.
    fn objects_of_the_other() -> Vec<String> {
        vec![key(3).large_object(), key(3).small_object()]
    }

    fn removed(statements: u64, reports: u64) -> Result<SolutionRemoved, RemoveSolutionError> {
        Ok(SolutionRemoved::Removed(RemovedSolution {
            comments: 0,
            votes: 0,
            statements,
            reports,
            images: vec![],
        }))
    }

    #[test]
    fn removing_a_solution_deletes_the_objects_of_its_images_and_no_other() {
        for remover in [
            Remover::Poster(ana()),
            Remover::Maintainer(ReportReason::Other),
        ] {
            let (solutions, store) = solution_with_images();

            let removal = remove_with(&solutions, &store, remover);

            let Ok(SolutionRemoved::Removed(removed)) = removal else {
                panic!("{removal:?}");
            };
            assert_eq!(removed.images, [key(1), key(2)]);
            assert_eq!(store.keys(), objects_of_the_other());
        }
    }

    #[test]
    fn a_removal_that_is_refused_leaves_the_objects() {
        let (solutions, store) = solution_with_images();

        let refused = remove_with(&solutions, &store, Remover::Poster(beto()));

        assert_eq!(refused, Err(RemoveSolutionError::NoSolution));
        assert_eq!(store.keys().len(), 6);
    }

    #[test]
    fn a_store_that_fails_does_not_fail_the_removal() {
        let (solutions, store) = solution_with_images();
        store.fail();

        let removal = remove_with(&solutions, &store, Remover::Poster(ana()));

        assert!(
            matches!(removal, Ok(SolutionRemoved::Removed(_))),
            "{removal:?}"
        );
        assert_eq!(solutions.solutions(), []);
    }

    /// The record of Ana's **Solution**, removed by `remover` at [`NOW`], not **Hidden**.
    fn record(remover: Remover) -> RemovalRecord {
        RemovalRecord::new(
            PostKind::Solution,
            1,
            NOW - Duration::hours(1),
            Some(ana()),
            None,
            remover,
            NOW,
        )
    }

    #[test]
    fn the_poster_removes_it_with_its_reports_and_every_statement_whoever_made_it() {
        let solutions = anas_solution()
            .with_statement(8, Some(beto()), NOW)
            .with_statement(9, None, NOW)
            .with_reports(2);

        let removal = remove(&solutions, Remover::Poster(ana()));

        assert_eq!(removal, removed(3, 2));
        assert_eq!(solutions.solutions(), []);
        assert_eq!(solutions.records(), [record(Remover::Poster(ana()))]);
    }

    #[test]
    fn its_repository_is_posted_again_under_a_new_number() {
        let solutions = anas_solution();
        remove(&solutions, Remover::Poster(ana())).unwrap();

        let caps = PostingCaps::POSTS.in_force(NOW - Duration::days(30), NOW);
        let again =
            block_on(solutions.post(&a_solution_by(ana(), NOW), 7, &caps, &NewTagCap::at(NOW)))
                .unwrap();

        assert!(
            matches!(again, SolutionPosting::Posted { number: 2, .. }),
            "{again:?}"
        );
    }

    #[test]
    fn someone_elses_solution_is_no_solution_to_a_member_and_stays() {
        let solutions = anas_solution().with_statement(8, Some(beto()), NOW);

        let removal = remove(&solutions, Remover::Poster(beto()));

        assert_eq!(removal, Err(RemoveSolutionError::NoSolution));
        assert_eq!(solutions.solutions()[0].1, [7, 8]);
        assert_eq!(solutions.records(), []);
    }

    #[test]
    fn a_number_no_solution_has_is_no_solution() {
        let solutions = InMemorySolutions::default();

        assert_eq!(
            remove(&solutions, Remover::Poster(ana())),
            Err(RemoveSolutionError::NoSolution)
        );
    }

    #[test]
    fn the_poster_removes_a_hidden_solution_and_the_record_keeps_the_hide() {
        let solutions = anas_solution().all_hidden();

        let removal = remove(&solutions, Remover::Poster(ana()));

        assert_eq!(removal, removed(1, 0));
        assert!(solutions.records()[0].hide().is_some());
    }

    #[test]
    fn a_second_press_by_the_poster_is_already_removed_and_by_anyone_else_is_no_solution() {
        let solutions = anas_solution();
        remove(&solutions, Remover::Poster(ana())).unwrap();

        assert_eq!(
            remove(&solutions, Remover::Poster(ana())),
            Ok(SolutionRemoved::AlreadyRemoved)
        );
        for remover in [
            Remover::Poster(beto()),
            Remover::Maintainer(ReportReason::Other),
        ] {
            assert_eq!(
                remove(&solutions, remover),
                Err(RemoveSolutionError::NoSolution)
            );
        }
        assert_eq!(solutions.records().len(), 1);
    }

    #[test]
    fn a_member_who_left_the_site_a_moment_ago_removes_nothing() {
        let solutions = anas_solution().without_member(ana());

        let removal = remove(&solutions, Remover::Poster(ana()));

        assert_eq!(removal, Err(RemoveSolutionError::NoMember));
        assert_eq!(solutions.solutions().len(), 1);
    }

    #[test]
    fn its_votes_go_with_it_and_are_counted() {
        let solutions = anas_solution();
        for voter in [ana(), beto()] {
            block_on(solutions.cast(1, voter, NOW)).unwrap();
        }

        let removal = remove(&solutions, Remover::Poster(ana())).unwrap();

        let SolutionRemoved::Removed(gone) = removal else {
            panic!("{removal:?}");
        };
        assert_eq!(gone.votes, 2);
        assert_eq!(solutions.votes(), []);
    }

    #[test]
    fn a_maintainer_removes_a_members_solution_and_the_record_keeps_the_reason() {
        let solutions = anas_solution();
        let maintainer = Remover::Maintainer(ReportReason::SpamOrAdvertising);

        assert_eq!(remove(&solutions, maintainer), removed(1, 0));
        assert_eq!(solutions.records(), [record(maintainer)]);
    }

    #[test]
    fn a_repository_that_fails_is_an_error() {
        let solutions = anas_solution();
        solutions.fail();

        assert_eq!(
            remove(&solutions, Remover::Poster(ana())),
            Err(RemoveSolutionError::Repository(RepositoryError))
        );
    }
}
