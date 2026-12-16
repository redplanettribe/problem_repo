use domain::problems::Hiding;
use domain::reports::ReportReason;
use domain::solutions::application::{
    HideSolutionError, UnhideSolutionError, hide_solution, unhide_solution,
};
use sqlx::PgPool;
use time::OffsetDateTime;

use super::infrastructure::PgSolutionRepository;
use crate::operator_arguments::reason_names;
use crate::problems::problem_number;

/// What `backend solution hide` or `backend solution unhide` was given cannot be read. The
/// command reads it before it connects to anything, so nothing changed.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum UnreadableSolutionCommand {
    /// `--number` was not a **Solution's** number as the site writes it.
    #[error("`{0}` is not a Solution's number; write it as its address does, such as 12")]
    NotANumber(String),
    /// `--reason` was not one of the four reasons.
    #[error("`{0}` is not a reason to hide a Solution; give one of {reasons}", reasons = reason_names())]
    UnknownReason(String),
}

/// The **Solution** number a command was given, written as its address writes it, which is how
/// a **Problem's** is written (ADR 0018).
///
/// # Errors
///
/// [`UnreadableSolutionCommand::NotANumber`] for anything else.
pub fn solution_number_given(number: &str) -> Result<i64, UnreadableSolutionCommand> {
    problem_number(number).ok_or_else(|| UnreadableSolutionCommand::NotANumber(number.to_owned()))
}

/// What `backend solution hide --number <n> --reason <category> [--note <text>]` asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SolutionToHide {
    number: i64,
    reason: ReportReason,
    note: String,
}

impl SolutionToHide {
    /// Reads what the command was given: a number, one of the four reasons by the name a
    /// **Report** gives it, and the note, if any.
    ///
    /// # Errors
    ///
    /// [`UnreadableSolutionCommand`] names the first of the number and the reason it cannot
    /// read.
    pub fn read(
        number: &str,
        reason: &str,
        note: Option<&str>,
    ) -> Result<Self, UnreadableSolutionCommand> {
        let number = solution_number_given(number)?;
        let reason = ReportReason::from_name(reason)
            .ok_or_else(|| UnreadableSolutionCommand::UnknownReason(reason.to_owned()))?;
        Ok(Self {
            number,
            reason,
            note: note.unwrap_or_default().to_owned(),
        })
    }
}

/// Why `backend solution hide` or `backend solution unhide` changed nothing.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SolutionCommandError {
    /// No **Solution** has the number, **Hidden** or not.
    #[error("no Solution has the number {0}; nothing changed")]
    NoSolution(i64),
    /// The **Solution** was already **Hidden**, and keeps what was recorded then.
    #[error("Solution {0} is already Hidden; nothing changed")]
    AlreadyHidden(i64),
    /// The **Solution** was not **Hidden**.
    #[error("Solution {0} is not Hidden; nothing changed")]
    NotHidden(i64),
    /// The database refused; why is already in the log, and the **Solution** is as it was.
    #[error("the database refused; the Solution is as it was")]
    Failed,
}

/// Takes `solution` out of view now, for a maintainer acting on a **Report** (spec #333): it
/// records when, why and the note, and from then on the **Solution** answers like one that never
/// existed (ADR 0018) to everyone but its poster, and is in no **Problem's** list.
///
/// It logs the number, the reason and only whether a note was recorded: the note is for
/// maintainers, and may quote what the **Solution** said. A refusal is logged by the binary with
/// the error alone.
///
/// # Errors
///
/// [`SolutionCommandError`] when no **Solution** has the number, it is already **Hidden**, or
/// the database refused.
pub async fn hide_solution_by_number(
    pool: &PgPool,
    solution: &SolutionToHide,
) -> Result<(), SolutionCommandError> {
    let hiding = Hiding::new(solution.reason, &solution.note, OffsetDateTime::now_utc());
    let number = solution.number;
    hide_solution(&PgSolutionRepository::new(pool), number, &hiding)
        .await
        .map_err(|error| match error {
            HideSolutionError::NoSolution => SolutionCommandError::NoSolution(number),
            HideSolutionError::AlreadyHidden => SolutionCommandError::AlreadyHidden(number),
            HideSolutionError::Repository(_) => SolutionCommandError::Failed,
        })?;
    tracing::info!(
        number,
        reason = solution.reason.name(),
        noted = hiding.note().is_some(),
        "the Solution is Hidden"
    );
    Ok(())
}

/// Shows the **Hidden** **Solution** numbered `number` again, so a mistaken **Report** costs
/// nothing (spec #333): what was recorded when it was hidden is cleared, and it is back at its
/// address and on every shown **Problem** it addresses. It logs the number and the reason it
/// had been hidden for.
///
/// # Errors
///
/// [`SolutionCommandError`] when no **Solution** has the number, it is not **Hidden**, or the
/// database refused.
pub async fn unhide_solution_by_number(
    pool: &PgPool,
    number: i64,
) -> Result<(), SolutionCommandError> {
    let hiding = unhide_solution(&PgSolutionRepository::new(pool), number)
        .await
        .map_err(|error| match error {
            UnhideSolutionError::NoSolution => SolutionCommandError::NoSolution(number),
            UnhideSolutionError::NotHidden => SolutionCommandError::NotHidden(number),
            UnhideSolutionError::Repository(_) => SolutionCommandError::Failed,
        })?;
    tracing::info!(
        number,
        hidden_for = hiding.reason().name(),
        "the Solution is shown again"
    );
    Ok(())
}
