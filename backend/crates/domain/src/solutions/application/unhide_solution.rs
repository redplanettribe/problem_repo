use super::ports::{SolutionRepository, SolutionState};
use crate::members::application::RepositoryError;
use crate::problems::Hiding;

/// Why a **Solution** was not shown again. Nothing changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum UnhideSolutionError {
    /// No **Solution** has the number.
    #[error("no Solution has that number")]
    NoSolution,
    /// The **Solution** is not **Hidden**.
    #[error("the Solution is not Hidden")]
    NotHidden,
    /// Storage failed.
    #[error(transparent)]
    Repository(#[from] RepositoryError),
}

/// A maintainer shows the **Hidden** **Solution** numbered `number` again, so a mistaken
/// **Report** costs nothing (spec #333): when, why and the note are cleared, and it gets its
/// address back (ADR 0018).
///
/// Answers what had been recorded when it was hidden, for the maintainer's log.
///
/// # Errors
///
/// [`UnhideSolutionError`]: no **Solution** has the number, it is not **Hidden**, or storage
/// failed.
pub async fn unhide_solution<S: SolutionRepository>(
    solutions: &S,
    number: i64,
) -> Result<Hiding, UnhideSolutionError> {
    match solutions.state(number).await? {
        None => Err(UnhideSolutionError::NoSolution),
        Some(SolutionState::Shown) => Err(UnhideSolutionError::NotHidden),
        // Another unhide may land between the read and the write; the write then refuses.
        Some(SolutionState::Hidden(hiding)) if solutions.unhide(number).await? => Ok(hiding),
        Some(SolutionState::Hidden(_)) => Err(UnhideSolutionError::NotHidden),
    }
}

#[cfg(test)]
mod tests {
    use pollster::block_on;

    use super::super::fakes::{InMemorySolutions, a_solution_by};
    use super::*;
    use crate::members::application::fakes::{NOW, member};
    use crate::reports::ReportReason;

    /// A **Solution** numbered 1 that anyone can see, said to address the **Problem** numbered 7.
    fn shown() -> InMemorySolutions {
        InMemorySolutions::default().with_solution(a_solution_by(member(1, "ana").id(), NOW), 7)
    }

    /// The same one, **Hidden**.
    fn hidden() -> InMemorySolutions {
        shown().all_hidden()
    }

    #[test]
    fn a_hidden_solution_is_shown_again_and_what_was_recorded_is_answered() {
        let solutions = hidden();
        let before = solutions.solutions();

        let answered = block_on(unhide_solution(&solutions, 1));

        assert_eq!(answered, Ok(Hiding::new(ReportReason::Other, "", NOW)));
        assert_eq!(solutions.states(), [(1, SolutionState::Shown)]);
        assert_eq!(solutions.solutions(), before);
    }

    #[test]
    fn showing_a_number_no_solution_has_changes_nothing() {
        let solutions = hidden();

        let answered = block_on(unhide_solution(&solutions, 3));

        assert_eq!(answered, Err(UnhideSolutionError::NoSolution));
        assert!(matches!(
            solutions.states()[0],
            (1, SolutionState::Hidden(_))
        ));
    }

    #[test]
    fn showing_a_solution_that_is_not_hidden_is_refused() {
        let solutions = shown();

        let answered = block_on(unhide_solution(&solutions, 1));

        assert_eq!(answered, Err(UnhideSolutionError::NotHidden));
        assert_eq!(solutions.states(), [(1, SolutionState::Shown)]);
    }

    #[test]
    fn a_solution_that_cannot_be_shown_again_is_an_error() {
        let solutions = hidden();
        solutions.fail();

        let answered = block_on(unhide_solution(&solutions, 1));

        assert_eq!(
            answered,
            Err(UnhideSolutionError::Repository(RepositoryError))
        );
    }
}
