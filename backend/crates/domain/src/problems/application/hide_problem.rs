use super::ports::{ProblemRepository, ProblemState};
use crate::members::application::RepositoryError;
use crate::problems::Hiding;

/// Why a **Problem** was not hidden. Nothing changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum HideProblemError {
    /// No **Problem** has the number.
    #[error("no Problem has that number")]
    NoProblem,
    /// The **Problem** is already **Hidden**; what was recorded then is kept.
    #[error("the Problem is already Hidden")]
    AlreadyHidden,
    /// Storage failed.
    #[error(transparent)]
    Repository(#[from] RepositoryError),
}

/// A maintainer takes the **Problem** numbered `number` out of view, recording `hiding` on it
/// (spec #202). From then on no read shows it, and its address answers like one that never
/// existed (ADR 0018), until it is shown again.
///
/// # Errors
///
/// [`HideProblemError`]: no **Problem** has the number, it is already **Hidden**, or storage
/// failed.
pub async fn hide_problem<P: ProblemRepository>(
    problems: &P,
    number: i64,
    hiding: &Hiding,
) -> Result<(), HideProblemError> {
    match problems.state(number).await? {
        None => Err(HideProblemError::NoProblem),
        Some(ProblemState::Hidden(_)) => Err(HideProblemError::AlreadyHidden),
        // Another hide may land between the read and the write; the write then refuses.
        Some(ProblemState::Shown) if problems.hide(number, hiding).await? => Ok(()),
        Some(ProblemState::Shown) => Err(HideProblemError::AlreadyHidden),
    }
}

#[cfg(test)]
mod tests {
    use pollster::block_on;
    use time::{Duration, OffsetDateTime};

    use super::super::fakes::InMemoryProblems;
    use super::*;
    use crate::reports::ReportReason;

    const NOW: OffsetDateTime = OffsetDateTime::UNIX_EPOCH;

    fn hiding() -> Hiding {
        Hiding::new(ReportReason::PersonalData, "Names a neighbour", NOW)
    }

    fn site() -> InMemoryProblems {
        InMemoryProblems::default()
            .with_problem(1, ProblemState::Shown)
            .with_problem(2, ProblemState::Shown)
    }

    #[test]
    fn a_shown_problem_is_hidden_with_what_the_maintainer_recorded() {
        let problems = site();

        let hidden = block_on(hide_problem(&problems, 2, &hiding()));

        assert_eq!(hidden, Ok(()));
        assert_eq!(
            problems.states(),
            [
                (1, ProblemState::Shown),
                (2, ProblemState::Hidden(hiding()))
            ]
        );
    }

    #[test]
    fn hiding_a_number_no_problem_has_changes_nothing() {
        let problems = site();

        let hidden = block_on(hide_problem(&problems, 3, &hiding()));

        assert_eq!(hidden, Err(HideProblemError::NoProblem));
        assert_eq!(
            problems.states(),
            [(1, ProblemState::Shown), (2, ProblemState::Shown)]
        );
    }

    #[test]
    fn hiding_a_hidden_problem_again_keeps_what_was_recorded_first() {
        let problems = site().with_problem(1, ProblemState::Hidden(hiding()));
        let later = Hiding::new(
            ReportReason::SpamOrAdvertising,
            "",
            NOW + Duration::hours(1),
        );

        let again = block_on(hide_problem(&problems, 1, &later));

        assert_eq!(again, Err(HideProblemError::AlreadyHidden));
        assert_eq!(problems.states()[0], (1, ProblemState::Hidden(hiding())));
    }

    #[test]
    fn a_problem_that_cannot_be_hidden_is_an_error() {
        let problems = site();
        problems.fail();

        let hidden = block_on(hide_problem(&problems, 1, &hiding()));

        assert_eq!(hidden, Err(HideProblemError::Repository(RepositoryError)));
    }
}
