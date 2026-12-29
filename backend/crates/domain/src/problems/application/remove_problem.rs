use time::OffsetDateTime;

use super::ports::{ProblemRepository, RemovedProblem, Removing};
use crate::images::application::{ObjectStore, delete_objects};
use crate::members::application::RepositoryError;
use crate::problems::Remover;

/// What became of a removal that was not refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProblemRemoved {
    /// The **Problem** was erased, and this went with it.
    Removed(RemovedProblem),
    /// The **Member** removing had already removed it, as when "Sí, eliminar" is pressed
    /// twice; nothing changed.
    AlreadyRemoved,
}

/// Why a **Problem** was not removed. Nothing changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum RemoveProblemError {
    /// No **Problem** this remover may remove has the number: to a **Member**, someone else's
    /// Problem, one posted by nobody, or one whose record has forgotten them is no Problem.
    #[error("no Problem this remover may remove has that number")]
    NoProblem,
    /// The **Member** left the site while removing.
    #[error("the Member left the site")]
    NoMember,
    /// Storage failed.
    #[error(transparent)]
    Repository(#[from] RepositoryError),
}

/// `remover` erases the **Problem** numbered `number` at `now` (spec #249, ADR 0022): its
/// title, description, **Place**, **Votes** and **Reports** are deleted at once, with the
/// **Comments** under it, whoever posted them, which each leave a record of their own, and every
/// statement that a **Solution** addresses it, while each Solution stays, and a record with no
/// content is left, as [`RemovalRecord::new`](crate::problems::RemovalRecord::new)
/// builds it. Its address answers like a number never assigned from then on (ADR 0018).
///
/// Its **Images** go with it (spec #281, "Storing"): their rows in the same step, then, once
/// it is done, their objects, as [`delete_objects`] deletes them, so a store that fails fails
/// nothing and leaves them to the hourly cleanup.
///
/// The **Member** it is **posted by** removes it whatever **Votes** it has, **Hidden** or not.
/// Neither their consent to the **Privacy notice** in force nor `may_write` is asked: removing
/// only takes content off the site, so a **Blocked** Member and one on an older consent both
/// remove (ADR 0020). A maintainer removes any **Problem**, for a reason.
///
/// # Errors
///
/// [`RemoveProblemError`]: no **Problem** this remover may remove has the number, the Member
/// left the site meanwhile, or storage failed.
pub async fn remove_problem<P: ProblemRepository, S: ObjectStore>(
    problems: &P,
    store: &S,
    number: i64,
    remover: Remover,
    now: OffsetDateTime,
) -> Result<ProblemRemoved, RemoveProblemError> {
    match problems.remove(number, remover, now).await? {
        Removing::Removed(removed) => {
            for key in &removed.images {
                delete_objects(store, key).await;
            }
            Ok(ProblemRemoved::Removed(removed))
        }
        Removing::AlreadyRemoved => Ok(ProblemRemoved::AlreadyRemoved),
        Removing::NoProblem => Err(RemoveProblemError::NoProblem),
        Removing::NoMember => Err(RemoveProblemError::NoMember),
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

    use super::super::fakes::{InMemoryProblems, ana, beto, betos_problem, hide_the_first};
    use super::super::ports::PostState;
    use super::*;
    use crate::images::ImageKey;
    use crate::images::application::fakes::InMemoryStore;
    use crate::members::application::fakes::NOW;
    use crate::problems::{Hiding, PostKind, RecordedHide, RemovalRecord, Remover};
    use crate::reports::ReportReason;

    fn remove(
        problems: &InMemoryProblems,
        number: i64,
        remover: Remover,
    ) -> Result<ProblemRemoved, RemoveProblemError> {
        remove_with(problems, &InMemoryStore::default(), number, remover)
    }

    fn remove_with(
        problems: &InMemoryProblems,
        store: &InMemoryStore,
        number: i64,
        remover: Remover,
    ) -> Result<ProblemRemoved, RemoveProblemError> {
        block_on(remove_problem(problems, store, number, remover, NOW))
    }

    /// The key of an **Image**, written from `bits`.
    fn key(bits: u128) -> ImageKey {
        ImageKey::from_bits(bits)
    }

    /// Beto's **Problem**, numbered 1, with the **Images** keyed 1 and 2, and another numbered
    /// 2 with the one keyed 3; and a store holding the two objects of each.
    fn problems_with_images() -> (InMemoryProblems, InMemoryStore) {
        let problems = betos_problem()
            .with_problem(2, PostState::Shown)
            .with_image(1, key(1))
            .with_image(1, key(2))
            .with_image(2, key(3));
        let store = InMemoryStore::default();
        for bits in 1..=3 {
            block_on(store.put(&key(bits).large_object(), b"large".to_vec())).unwrap();
            block_on(store.put(&key(bits).small_object(), b"small".to_vec())).unwrap();
        }
        (problems, store)
    }

    /// The two objects of the **Image** keyed 3, in the store's order.
    fn objects_of_the_other() -> Vec<String> {
        vec![key(3).large_object(), key(3).small_object()]
    }

    fn by_beto() -> Remover {
        Remover::Poster(beto().id())
    }

    fn removed(votes: u64, reports: u64) -> Result<ProblemRemoved, RemoveProblemError> {
        Ok(ProblemRemoved::Removed(RemovedProblem {
            comments: 0,
            votes,
            reports,
            images: vec![],
        }))
    }

    /// The record of the **Problem** numbered 1, posted by Beto at `NOW` and removed by
    /// `remover` at `NOW`, not **Hidden**.
    fn record_of_the_first(remover: Remover) -> RemovalRecord {
        RemovalRecord::new(
            PostKind::Problem,
            1,
            NOW,
            Some(beto().id()),
            None,
            remover,
            NOW,
        )
    }

    #[test]
    fn the_poster_removes_their_problem_with_its_votes_and_reports() {
        let problems = betos_problem()
            .with_vote(1, ana().id())
            .with_vote(1, beto().id())
            .with_report(1);

        let removal = remove(&problems, 1, by_beto());

        assert_eq!(removal, removed(2, 1));
        assert_eq!(problems.states(), []);
        assert_eq!(problems.posts(), []);
        assert_eq!(problems.votes(), []);
        assert_eq!(problems.reports(), Vec::<i64>::new());
        assert_eq!(problems.records(), [record_of_the_first(by_beto())]);
    }

    #[test]
    fn a_problem_with_no_votes_is_removed_and_answers_none_went() {
        let problems = betos_problem();

        assert_eq!(remove(&problems, 1, by_beto()), removed(0, 0));
    }

    #[test]
    fn only_the_votes_and_reports_of_the_removed_problem_go() {
        let problems = betos_problem()
            .with_problem(2, PostState::Shown)
            .with_vote(1, ana().id())
            .with_vote(2, ana().id())
            .with_report(2);

        let removal = remove(&problems, 1, by_beto());

        assert_eq!(removal, removed(1, 0));
        assert_eq!(problems.votes(), [(2, ana().id())]);
        assert_eq!(problems.reports(), [2]);
    }

    #[test]
    fn someone_elses_problem_is_no_problem_to_a_member_and_stays() {
        let problems = betos_problem().with_vote(1, ana().id());

        let removal = remove(&problems, 1, Remover::Poster(ana().id()));

        assert_eq!(removal, Err(RemoveProblemError::NoProblem));
        assert_eq!(problems.states(), [(1, PostState::Shown)]);
        assert_eq!(problems.votes(), [(1, ana().id())]);
        assert_eq!(problems.records(), []);
    }

    #[test]
    fn a_problem_posted_by_nobody_is_no_problem_to_a_member() {
        let problems = InMemoryProblems::default().with_problem(1, PostState::Shown);

        let removal = remove(&problems, 1, by_beto());

        assert_eq!(removal, Err(RemoveProblemError::NoProblem));
        assert_eq!(problems.states(), [(1, PostState::Shown)]);
    }

    #[test]
    fn a_number_no_problem_has_is_no_problem() {
        let problems = betos_problem();

        assert_eq!(
            remove(&problems, 2, by_beto()),
            Err(RemoveProblemError::NoProblem)
        );
    }

    #[test]
    fn the_poster_removes_a_hidden_problem_and_the_record_keeps_the_hide_without_its_note() {
        let problems = betos_problem();
        let hidden_at = NOW - Duration::hours(1);
        let hiding = Hiding::new(ReportReason::PersonalData, "Names a neighbour", hidden_at);
        let problems = problems.with_problem(1, PostState::Hidden(hiding));

        let removal = remove(&problems, 1, by_beto());

        assert_eq!(removal, removed(0, 0));
        assert_eq!(problems.states(), []);
        assert_eq!(
            problems.records()[0].hide(),
            Some(RecordedHide {
                hidden_at,
                reason: ReportReason::PersonalData,
            })
        );
    }

    #[test]
    fn a_second_press_by_the_poster_is_answered_as_already_removed_and_changes_nothing() {
        let problems = betos_problem();
        remove(&problems, 1, by_beto()).unwrap();

        let again = remove(&problems, 1, by_beto());

        assert_eq!(again, Ok(ProblemRemoved::AlreadyRemoved));
        assert_eq!(problems.records(), [record_of_the_first(by_beto())]);
    }

    #[test]
    fn a_second_press_once_the_record_forgot_the_poster_is_no_problem() {
        let problems = betos_problem();
        let a_day_later = NOW + Duration::days(2);
        block_on(remove_problem(
            &problems,
            &InMemoryStore::default(),
            1,
            by_beto(),
            a_day_later,
        ))
        .unwrap();

        let again = block_on(remove_problem(
            &problems,
            &InMemoryStore::default(),
            1,
            by_beto(),
            a_day_later,
        ));

        assert_eq!(again, Err(RemoveProblemError::NoProblem));
        assert_eq!(problems.records()[0].posted_by(), None);
    }

    #[test]
    fn someone_else_pressing_on_a_removed_problem_is_answered_no_problem() {
        let problems = betos_problem();
        remove(&problems, 1, by_beto()).unwrap();

        let other = remove(&problems, 1, Remover::Poster(ana().id()));

        assert_eq!(other, Err(RemoveProblemError::NoProblem));
    }

    #[test]
    fn a_member_who_left_the_site_a_moment_ago_removes_nothing() {
        let problems = betos_problem().without_member(beto().id());

        let removal = remove(&problems, 1, by_beto());

        assert_eq!(removal, Err(RemoveProblemError::NoMember));
        assert_eq!(problems.states(), [(1, PostState::Shown)]);
    }

    #[test]
    fn a_maintainer_removes_a_members_problem_and_the_record_keeps_the_reason() {
        let problems = betos_problem().with_vote(1, ana().id());
        let maintainer = Remover::Maintainer(ReportReason::SpamOrAdvertising);

        let removal = remove(&problems, 1, maintainer);

        assert_eq!(removal, removed(1, 0));
        assert_eq!(problems.records(), [record_of_the_first(maintainer)]);
        assert_eq!(
            problems.records()[0].removed_reason(),
            Some(ReportReason::SpamOrAdvertising)
        );
    }

    #[test]
    fn a_maintainer_removes_a_hidden_problem_and_one_posted_by_nobody() {
        let problems = betos_problem().with_problem(2, PostState::Shown);
        hide_the_first(&problems);
        let maintainer = Remover::Maintainer(ReportReason::Other);

        let first = remove(&problems, 1, maintainer);
        let second = remove(&problems, 2, maintainer);

        assert_eq!((first, second), (removed(0, 0), removed(0, 0)));
        assert_eq!(problems.states(), []);
        let records = problems.records();
        assert!(records[0].hide().is_some());
        assert_eq!(records[1].posted_by(), None);
    }

    #[test]
    fn a_maintainer_removing_a_number_already_removed_is_answered_no_problem() {
        let problems = betos_problem();
        let maintainer = Remover::Maintainer(ReportReason::Other);
        remove(&problems, 1, maintainer).unwrap();

        assert_eq!(
            remove(&problems, 1, maintainer),
            Err(RemoveProblemError::NoProblem)
        );
    }

    #[test]
    fn a_problem_that_cannot_be_removed_is_an_error() {
        let problems = betos_problem();
        problems.fail();

        let removal = remove(&problems, 1, by_beto());

        assert_eq!(
            removal,
            Err(RemoveProblemError::Repository(RepositoryError))
        );
    }

    #[test]
    fn the_poster_removes_a_problem_and_the_rows_and_objects_of_its_images_go_with_it() {
        let (problems, store) = problems_with_images();

        let removal = remove_with(&problems, &store, 1, by_beto());

        assert_eq!(
            removal,
            Ok(ProblemRemoved::Removed(RemovedProblem {
                comments: 0,
                votes: 0,
                reports: 0,
                images: vec![key(1), key(2)],
            }))
        );
        assert_eq!(problems.images(), [(2, key(3))]);
        assert_eq!(store.keys(), objects_of_the_other());
    }

    #[test]
    fn a_maintainer_removes_a_problem_and_the_objects_of_its_images_go_with_it() {
        let (problems, store) = problems_with_images();

        let removal = remove_with(
            &problems,
            &store,
            1,
            Remover::Maintainer(ReportReason::Other),
        );

        assert!(removal.is_ok(), "{removal:?}");
        assert_eq!(store.keys(), objects_of_the_other());
    }

    #[test]
    fn a_store_that_fails_does_not_fail_the_removal() {
        let (problems, store) = problems_with_images();
        store.fail();

        let removal = remove_with(&problems, &store, 1, by_beto());

        assert!(
            matches!(removal, Ok(ProblemRemoved::Removed(_))),
            "{removal:?}"
        );
        assert_eq!(problems.states(), [(2, PostState::Shown)]);
        assert_eq!(problems.images(), [(2, key(3))]);
    }

    #[test]
    fn a_refused_removal_keeps_the_images_and_their_objects() {
        let (problems, store) = problems_with_images();

        let removal = remove_with(&problems, &store, 1, Remover::Poster(ana().id()));

        assert_eq!(removal, Err(RemoveProblemError::NoProblem));
        assert_eq!(problems.images().len(), 3);
        assert_eq!(store.keys().len(), 6);
    }

    #[test]
    fn a_removal_that_fails_keeps_the_objects() {
        let (problems, store) = problems_with_images();
        problems.fail();

        let removal = remove_with(&problems, &store, 1, by_beto());

        assert_eq!(
            removal,
            Err(RemoveProblemError::Repository(RepositoryError))
        );
        assert_eq!(store.keys().len(), 6);
    }
}
