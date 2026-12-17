use time::OffsetDateTime;

use super::ports::{RemovedSolution, SolutionRemoving, SolutionRepository};
use crate::members::application::RepositoryError;
use crate::problems::Remover;

/// What became of a removal that was not refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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
/// content, every statement that it addresses a **Problem**, whoever made it, and its **Reports**
/// are deleted at once, and a record with no content is left, as
/// [`RemovalRecord::new`](crate::problems::RemovalRecord::new) builds it. Its address answers like
/// a number never assigned from then on (ADR 0018), and its **Repository** may be posted again at
/// once, as a new **Solution**.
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
pub async fn remove_solution<S: SolutionRepository>(
    solutions: &S,
    number: i64,
    remover: Remover,
    now: OffsetDateTime,
) -> Result<SolutionRemoved, RemoveSolutionError> {
    match solutions.remove(number, remover, now).await? {
        SolutionRemoving::Removed(removed) => Ok(SolutionRemoved::Removed(removed)),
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
    use super::*;
    use crate::members::MemberId;
    use crate::members::application::fakes::{NOW, member};
    use crate::problems::{PostKind, PostingCaps, RemovalRecord};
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
        block_on(remove_solution(solutions, 1, remover, NOW))
    }

    fn removed(statements: u64, reports: u64) -> Result<SolutionRemoved, RemoveSolutionError> {
        Ok(SolutionRemoved::Removed(RemovedSolution {
            statements,
            reports,
        }))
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
        let again = block_on(solutions.post(&a_solution_by(ana(), NOW), 7, &caps)).unwrap();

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
