use domain::problems::Hiding;
use domain::problems::application::{
    HideProblemError, UnhideProblemError, hide_problem, unhide_problem,
};
use domain::reports::ReportReason;
use sqlx::PgPool;
use time::OffsetDateTime;

use super::http::problem_number;
use super::infrastructure::PgProblemRepository;

/// What `backend problem hide` or `backend problem unhide` was given cannot be read. The
/// command reads it before it connects to anything, so nothing changed.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum UnreadableProblemCommand {
    /// `--number` was not a **Problem's** number as the site writes it.
    #[error("`{0}` is not a Problem's number; write it as its address does, such as 12")]
    NotANumber(String),
    /// `--reason` was not one of the four reasons.
    #[error("`{0}` is not a reason to hide a Problem; give one of {reasons}", reasons = reason_names())]
    UnknownReason(String),
}

/// The names of the four reasons, as the command takes them.
fn reason_names() -> String {
    let names = ReportReason::ALL.map(ReportReason::name);
    let (last, others) = names.split_last().unwrap_or((&"", &[]));
    format!("{} or {last}", others.join(", "))
}

/// The **Problem** number a command was given, written as its address writes it (ADR 0018).
///
/// # Errors
///
/// [`UnreadableProblemCommand::NotANumber`] for anything else.
pub fn problem_number_given(number: &str) -> Result<i64, UnreadableProblemCommand> {
    problem_number(number).ok_or_else(|| UnreadableProblemCommand::NotANumber(number.to_owned()))
}

/// What `backend problem hide --number <n> --reason <category> [--note <text>]` asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProblemToHide {
    number: i64,
    reason: ReportReason,
    note: String,
}

impl ProblemToHide {
    /// Reads what the command was given: a number, one of the four reasons by the name a
    /// **Report** gives it, and the note, if any.
    ///
    /// # Errors
    ///
    /// [`UnreadableProblemCommand`] names the first of the number and the reason it cannot
    /// read.
    pub fn read(
        number: &str,
        reason: &str,
        note: Option<&str>,
    ) -> Result<Self, UnreadableProblemCommand> {
        let number = problem_number_given(number)?;
        let reason = ReportReason::from_name(reason)
            .ok_or_else(|| UnreadableProblemCommand::UnknownReason(reason.to_owned()))?;
        Ok(Self {
            number,
            reason,
            note: note.unwrap_or_default().to_owned(),
        })
    }

    /// The number of the **Problem** to hide.
    #[must_use]
    pub const fn number(&self) -> i64 {
        self.number
    }

    /// The name of the reason it is hidden for.
    #[must_use]
    pub const fn reason(&self) -> &'static str {
        self.reason.name()
    }
}

/// Why `backend problem hide` or `backend problem unhide` changed nothing.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ProblemCommandError {
    /// No **Problem** has the number, **Hidden** or not.
    #[error("no Problem has the number {0}; nothing changed")]
    NoProblem(i64),
    /// The **Problem** was already **Hidden**, and keeps what was recorded then.
    #[error("Problem {0} is already Hidden; nothing changed")]
    AlreadyHidden(i64),
    /// The **Problem** was not **Hidden**.
    #[error("Problem {0} is not Hidden; nothing changed")]
    NotHidden(i64),
    /// The database refused; why is already in the log, and the **Problem** is as it was.
    #[error("the database refused; the Problem is as it was")]
    Failed,
}

/// Takes `problem` out of view now, for a maintainer acting on a **Report** (spec #202): it
/// records when, why and the note, and from then on the **Problem** answers like one that
/// never existed (ADR 0018). Answers whether a note was recorded, for the log: a blank one is
/// not.
///
/// # Errors
///
/// [`ProblemCommandError`] when no **Problem** has the number, it is already **Hidden**, or
/// the database refused.
pub async fn hide_problem_by_number(
    pool: &PgPool,
    problem: &ProblemToHide,
) -> Result<bool, ProblemCommandError> {
    let hiding = Hiding::new(problem.reason, &problem.note, OffsetDateTime::now_utc());
    let number = problem.number;
    hide_problem(&PgProblemRepository::new(pool), number, &hiding)
        .await
        .map_err(|error| match error {
            HideProblemError::NoProblem => ProblemCommandError::NoProblem(number),
            HideProblemError::AlreadyHidden => ProblemCommandError::AlreadyHidden(number),
            HideProblemError::Repository(_) => ProblemCommandError::Failed,
        })?;
    Ok(hiding.note().is_some())
}

/// Shows the **Hidden** **Problem** numbered `number` again, so a mistaken **Report** costs
/// nothing (spec #202): what was recorded when it was hidden is cleared, and it gets its
/// address back. Answers the name of the reason it had been hidden for.
///
/// # Errors
///
/// [`ProblemCommandError`] when no **Problem** has the number, it is not **Hidden**, or the
/// database refused.
pub async fn unhide_problem_by_number(
    pool: &PgPool,
    number: i64,
) -> Result<&'static str, ProblemCommandError> {
    let hiding = unhide_problem(&PgProblemRepository::new(pool), number)
        .await
        .map_err(|error| match error {
            UnhideProblemError::NoProblem => ProblemCommandError::NoProblem(number),
            UnhideProblemError::NotHidden => ProblemCommandError::NotHidden(number),
            UnhideProblemError::Repository(_) => ProblemCommandError::Failed,
        })?;
    Ok(hiding.reason().name())
}
