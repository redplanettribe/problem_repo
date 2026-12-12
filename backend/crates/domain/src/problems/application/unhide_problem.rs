use super::ports::{ProblemRepository, ProblemState};
use crate::members::application::RepositoryError;
use crate::problems::Hiding;

/// Why a **Problem** was not shown again. Nothing changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum UnhideProblemError {
    /// No **Problem** has the number.
    #[error("no Problem has that number")]
    NoProblem,
    /// The **Problem** is not **Hidden**.
    #[error("the Problem is not Hidden")]
    NotHidden,
    /// Storage failed.
    #[error(transparent)]
    Repository(#[from] RepositoryError),
}

/// A maintainer shows the **Hidden** **Problem** numbered `number` again, so a mistaken
/// **Report** costs nothing (spec #202): when, why and the note are cleared, and it gets its
/// address back (ADR 0018).
///
/// Answers what had been recorded when it was hidden, for the maintainer's log.
///
/// # Errors
///
/// [`UnhideProblemError`]: no **Problem** has the number, it is not **Hidden**, or storage
/// failed.
pub async fn unhide_problem<P: ProblemRepository>(
    problems: &P,
    number: i64,
) -> Result<Hiding, UnhideProblemError> {
    match problems.state(number).await? {
        None => Err(UnhideProblemError::NoProblem),
        Some(ProblemState::Shown) => Err(UnhideProblemError::NotHidden),
        // Another unhide may land between the read and the write; the write then refuses.
        Some(ProblemState::Hidden(hiding)) if problems.unhide(number).await? => Ok(hiding),
        Some(ProblemState::Hidden(_)) => Err(UnhideProblemError::NotHidden),
    }
}

#[cfg(test)]
mod tests {
    use pollster::block_on;
    use time::OffsetDateTime;

    use super::super::fakes::InMemoryProblems;
    use super::*;
    use crate::reports::ReportReason;

    const NOW: OffsetDateTime = OffsetDateTime::UNIX_EPOCH;

    fn hiding() -> Hiding {
        Hiding::new(ReportReason::OffensiveOrIllegal, "", NOW)
    }

    fn site() -> InMemoryProblems {
        InMemoryProblems::default()
            .with_problem(1, ProblemState::Hidden(hiding()))
            .with_problem(2, ProblemState::Shown)
    }

    #[test]
    fn a_hidden_problem_is_shown_again_and_what_was_recorded_is_answered() {
        let problems = site();

        let shown = block_on(unhide_problem(&problems, 1));

        assert_eq!(shown, Ok(hiding()));
        assert_eq!(
            problems.states(),
            [(1, ProblemState::Shown), (2, ProblemState::Shown)]
        );
    }

    #[test]
    fn showing_a_number_no_problem_has_changes_nothing() {
        let problems = site();

        let shown = block_on(unhide_problem(&problems, 3));

        assert_eq!(shown, Err(UnhideProblemError::NoProblem));
        assert_eq!(problems.states()[0], (1, ProblemState::Hidden(hiding())));
    }

    #[test]
    fn showing_a_problem_that_is_not_hidden_is_refused() {
        let problems = site();

        let shown = block_on(unhide_problem(&problems, 2));

        assert_eq!(shown, Err(UnhideProblemError::NotHidden));
        assert_eq!(problems.states()[1], (2, ProblemState::Shown));
    }

    #[test]
    fn a_problem_that_cannot_be_shown_again_is_an_error() {
        let problems = site();
        problems.fail();

        let shown = block_on(unhide_problem(&problems, 1));

        assert_eq!(shown, Err(UnhideProblemError::Repository(RepositoryError)));
    }
}
