use super::ports::{SolutionRepository, SolutionState};
use crate::members::application::RepositoryError;
use crate::problems::Hiding;

/// Why a **Solution** was not hidden. Nothing changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum HideSolutionError {
    /// No **Solution** has the number.
    #[error("no Solution has that number")]
    NoSolution,
    /// The **Solution** is already **Hidden**; what was recorded then is kept.
    #[error("the Solution is already Hidden")]
    AlreadyHidden,
    /// Storage failed.
    #[error(transparent)]
    Repository(#[from] RepositoryError),
}

/// A maintainer takes the **Solution** numbered `number` out of view, recording `hiding` on it
/// (spec #333). Until it is shown again, its address answers like one that never existed to
/// everyone but the **Member** it is **posted by** (ADR 0018), and no **Problem** lists it. The
/// statements that it addresses a **Problem** stay, so showing it again brings everything back.
///
/// # Errors
///
/// [`HideSolutionError`]: no **Solution** has the number, it is already **Hidden**, or storage
/// failed.
pub async fn hide_solution<S: SolutionRepository>(
    solutions: &S,
    number: i64,
    hiding: &Hiding,
) -> Result<(), HideSolutionError> {
    match solutions.state(number).await? {
        None => Err(HideSolutionError::NoSolution),
        Some(SolutionState::Hidden(_)) => Err(HideSolutionError::AlreadyHidden),
        // Another hide may land between the read and the write; the write then refuses.
        Some(SolutionState::Shown) if solutions.hide(number, hiding).await? => Ok(()),
        Some(SolutionState::Shown) => Err(HideSolutionError::AlreadyHidden),
    }
}

#[cfg(test)]
mod tests {
    use pollster::block_on;
    use time::Duration;

    use super::super::fakes::{InMemorySolutions, a_solution_by};
    use super::*;
    use crate::members::application::fakes::{NOW, member};
    use crate::reports::ReportReason;

    fn hiding() -> Hiding {
        Hiding::new(ReportReason::PersonalData, "Names a neighbour", NOW)
    }

    /// Two **Solutions** anyone can see, numbered 1 and 2, said to address the **Problem**
    /// numbered 7.
    fn site() -> InMemorySolutions {
        let solution = a_solution_by(member(1, "ana").id(), NOW);
        InMemorySolutions::default()
            .with_solution(solution.clone(), 7)
            .with_solution(solution, 7)
    }

    #[test]
    fn a_shown_solution_is_hidden_with_what_the_maintainer_recorded_and_its_statements_stay() {
        let solutions = site();
        let before = solutions.solutions();

        let hidden = block_on(hide_solution(&solutions, 2, &hiding()));

        assert_eq!(hidden, Ok(()));
        assert_eq!(
            solutions.states(),
            [
                (1, SolutionState::Shown),
                (2, SolutionState::Hidden(hiding()))
            ]
        );
        assert_eq!(solutions.solutions(), before);
    }

    #[test]
    fn hiding_a_number_no_solution_has_changes_nothing() {
        let solutions = site();

        let hidden = block_on(hide_solution(&solutions, 3, &hiding()));

        assert_eq!(hidden, Err(HideSolutionError::NoSolution));
        assert_eq!(
            solutions.states(),
            [(1, SolutionState::Shown), (2, SolutionState::Shown)]
        );
    }

    #[test]
    fn hiding_a_hidden_solution_again_keeps_what_was_recorded_first() {
        let solutions = site();
        let later = Hiding::new(
            ReportReason::SpamOrAdvertising,
            "",
            NOW + Duration::hours(1),
        );

        let first = block_on(hide_solution(&solutions, 1, &hiding()));
        let again = block_on(hide_solution(&solutions, 1, &later));

        assert_eq!(first, Ok(()));
        assert_eq!(again, Err(HideSolutionError::AlreadyHidden));
        assert_eq!(solutions.states()[0], (1, SolutionState::Hidden(hiding())));
    }

    #[test]
    fn a_solution_that_cannot_be_hidden_is_an_error() {
        let solutions = site();
        solutions.fail();

        let hidden = block_on(hide_solution(&solutions, 1, &hiding()));

        assert_eq!(hidden, Err(HideSolutionError::Repository(RepositoryError)));
    }
}
