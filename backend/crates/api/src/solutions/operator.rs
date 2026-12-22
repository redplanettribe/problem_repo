use domain::problems::{Hiding, PostKind, Remover};
use domain::reports::ReportReason;
use domain::solutions::application::{
    self, HideSolutionError, RemoveSolutionError, SolutionRemoved, StopAddressingError,
    UnhideSolutionError, hide_solution, remove_solution, unhide_solution,
};
use sqlx::PgPool;
use time::{Date, OffsetDateTime};

use super::infrastructure::PgSolutionRepository;
use crate::images::StoreAdapter;
use crate::operator_arguments::{NotADate, date_given, reason_names};
use crate::problems::{
    ListRemovalsError, RemovalsReapplied, UnreadableRemoval, post_number, read_removals,
    removals_since, removed, write_removals,
};

/// What `backend solution hide`, `unhide`, `remove` or `stop-addressing` was given cannot be
/// read. The command reads it before it connects to anything, so nothing changed.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum UnreadableSolutionCommand {
    /// `--number` was not a **Solution's** number as the site writes it.
    #[error("`{0}` is not a Solution's number; write it as its address does, such as 12")]
    NotANumber(String),
    /// `--reason` was not one of the four reasons.
    #[error("`{0}` is not a reason to hide a Solution; give one of {reasons}", reasons = reason_names())]
    UnknownReason(String),
    /// `--reason` of `backend solution remove` was not one of the four reasons.
    #[error("`{0}` is not a reason to remove a Solution; give one of {reasons}", reasons = reason_names())]
    UnknownReasonToRemove(String),
    /// `--problem` was not a **Problem's** number as the site writes it.
    #[error("`{0}` is not a Problem's number; write it as its address does, such as 12")]
    NotAProblemsNumber(String),
}

/// The **Solution** number a command was given, written as its address writes it, which is how
/// a **Problem's** is written (ADR 0018).
///
/// # Errors
///
/// [`UnreadableSolutionCommand::NotANumber`] for anything else.
pub fn solution_number_given(number: &str) -> Result<i64, UnreadableSolutionCommand> {
    post_number(number).ok_or_else(|| UnreadableSolutionCommand::NotANumber(number.to_owned()))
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

/// What `backend solution remove --number <n> --reason <category>` asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SolutionToRemove {
    number: i64,
    reason: ReportReason,
}

impl SolutionToRemove {
    /// Reads what the command was given: a number and one of the four reasons a hide takes, by
    /// the name a **Report** gives it.
    ///
    /// # Errors
    ///
    /// [`UnreadableSolutionCommand`] names the first of the number and the reason it cannot
    /// read.
    pub fn read(number: &str, reason: &str) -> Result<Self, UnreadableSolutionCommand> {
        let number = solution_number_given(number)?;
        let reason = ReportReason::from_name(reason)
            .ok_or_else(|| UnreadableSolutionCommand::UnknownReasonToRemove(reason.to_owned()))?;
        Ok(Self { number, reason })
    }
}

/// What `backend solution stop-addressing --number <n> --problem <n>` asks for: that a
/// **Solution** no longer addresses a **Problem**.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AddressingToStop {
    solution: i64,
    problem: i64,
}

impl AddressingToStop {
    /// Reads what the command was given: the number of the **Solution** and that of the
    /// **Problem**.
    ///
    /// # Errors
    ///
    /// [`UnreadableSolutionCommand`] names the first of the two it cannot read.
    pub fn read(number: &str, problem: &str) -> Result<Self, UnreadableSolutionCommand> {
        Ok(Self {
            solution: solution_number_given(number)?,
            problem: post_number(problem)
                .ok_or_else(|| UnreadableSolutionCommand::NotAProblemsNumber(problem.to_owned()))?,
        })
    }
}

/// Why `backend solution hide`, `unhide`, `remove` or `stop-addressing` changed nothing.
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
    /// The **Solution** was already **Removed**, by its poster or a maintainer, and its record
    /// stays as it was.
    #[error("Solution {0} is already Removed; nothing changed")]
    AlreadyRemoved(i64),
    /// Nobody said that the **Solution** addresses the **Problem**, or no **Problem** has the
    /// number.
    #[error("Solution {solution} does not address Problem {problem}; nothing changed")]
    DoesNotAddress {
        /// The number of the **Solution**.
        solution: i64,
        /// The number given as the **Problem's**.
        problem: i64,
    },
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

/// Erases `solution` now, for a maintainer acting on a data request or plainly illegal content
/// (spec #333): the same use case as "Sí, eliminar", as a maintainer, so it removes any
/// **Solution**, **Hidden** or shown, posted by a **Member** or by nobody, with its **Votes**,
/// every statement about it and its **Reports**. The record is the one the poster's removal leaves, with the
/// reason, so the **Solution** still counts toward its poster's caps. Its **Images** go with
/// it, their objects deleted from `store` once the removal is stored.
///
/// It logs the number, the reason and how many **Votes**, statements, **Reports** and **Images**
/// went, and never what the **Solution** was: the log is not a copy of what was erased. A refusal is logged by the
/// binary with the error alone.
///
/// # Errors
///
/// [`SolutionCommandError`] when no **Solution** has the number, it is already **Removed**, or
/// the database refused.
pub async fn remove_solution_by_number(
    pool: &PgPool,
    store: &StoreAdapter,
    solution: &SolutionToRemove,
) -> Result<(), SolutionCommandError> {
    let number = solution.number;
    let removal = remove_solution(
        &PgSolutionRepository::new(pool),
        store,
        number,
        Remover::Maintainer(solution.reason),
        OffsetDateTime::now_utc(),
    )
    .await;
    let gone = match removal {
        Ok(SolutionRemoved::Removed(gone)) => gone,
        // The use case tells only the Member a record names that they removed it already, so to
        // a maintainer a number already Removed is no Solution; the record tells which.
        Ok(SolutionRemoved::AlreadyRemoved) | Err(RemoveSolutionError::NoSolution) => {
            return Err(match removed(pool, PostKind::Solution, number).await {
                Ok(true) => SolutionCommandError::AlreadyRemoved(number),
                Ok(false) => SolutionCommandError::NoSolution(number),
                Err(error) => {
                    tracing::error!(%error, "cannot read whether the Solution was Removed");
                    SolutionCommandError::Failed
                }
            });
        }
        // A maintainer is no Member, so only storage can fail here, and the adapter logged why.
        Err(RemoveSolutionError::NoMember | RemoveSolutionError::Repository(_)) => {
            return Err(SolutionCommandError::Failed);
        }
    };
    tracing::info!(
        number,
        reason = solution.reason.name(),
        votes = gone.votes,
        statements = gone.statements,
        reports = gone.reports,
        images = gone.images.len(),
        "a maintainer removed a Solution"
    );
    Ok(())
}

/// Stops a **Solution** from addressing a **Problem** it was wrongly or abusively said to
/// address, for a maintainer acting on a **Report** (spec #333): deletes the statement that a **Solution** addresses a **Problem**, whoever made it, a
/// **Member** who left the site included. It may be the Solution's last one, which then says that
/// it addresses none. It logs the two numbers, and never who made it.
///
/// # Errors
///
/// [`SolutionCommandError`] when no **Solution** has the number, nobody said that it addresses
/// the **Problem**, or the database refused.
pub async fn stop_addressing(
    pool: &PgPool,
    addressing: &AddressingToStop,
) -> Result<(), SolutionCommandError> {
    let AddressingToStop { solution, problem } = *addressing;
    application::stop_addressing(&PgSolutionRepository::new(pool), solution, problem)
        .await
        .map_err(|error| match error {
            StopAddressingError::NoSolution => SolutionCommandError::NoSolution(solution),
            StopAddressingError::NotSaid => {
                SolutionCommandError::DoesNotAddress { solution, problem }
            }
            StopAddressingError::Repository(_) => SolutionCommandError::Failed,
        })?;
    tracing::info!(
        number = solution,
        problem,
        "the Solution no longer addresses the Problem"
    );
    Ok(())
}

/// The day `backend solution removals --since <date>` was given, written as `YYYY-MM-DD`. The
/// command reads it before it connects to anything.
///
/// # Errors
///
/// [`NotADate`] when `since` is not a date written that way, a time included.
pub fn solution_removals_since(since: &str) -> Result<Date, NotADate> {
    date_given(since)
}

/// The list of removals of **Solutions**: every one removed since the start of `since`, in UTC,
/// one per line as `solution <number> <when it was removed, RFC 3339>`, followed by ` <reason>`
/// when a maintainer removed it, from the earliest to the latest. When nothing was removed, it
/// is empty.
///
/// The Operator saves it before restoring a database backup, beside the list of **Problems**
/// that [`list_removals`](crate::list_removals) writes, and hands it to
/// [`reapply_solution_removals`] afterwards. Its first word keeps either command from applying
/// the other's list.
///
/// # Errors
///
/// [`ListRemovalsError`] when the database refused.
pub async fn list_solution_removals(
    pool: &PgPool,
    since: Date,
) -> Result<String, ListRemovalsError> {
    let removals = removals_since(pool, PostKind::Solution, since.midnight().assume_utc())
        .await
        .map_err(|error| {
            tracing::error!(%error, "cannot read the removals");
            ListRemovalsError
        })?;
    write_removals(PostKind::Solution, &removals).map_err(|error| {
        tracing::error!(%error, "cannot write when a Solution was removed");
        ListRemovalsError
    })
}

/// Why [`reapply_solution_removals`] could not finish.
#[derive(Debug, thiserror::Error)]
pub enum ReapplySolutionRemovalsError {
    /// A line of the list is not one [`list_solution_removals`] writes, as every line of the
    /// list of **Problems** is not. Nothing changed.
    #[error(
        "line {0} of the list of removals is not the word `solution`, a Solution's number, when \
         it was removed and the reason, if any"
    )]
    UnreadableLine(usize),
    /// The database refused; why is already in the log. The removals before the one that
    /// failed are applied; running the command again applies the rest.
    #[error("the database refused; running the command again applies the rest")]
    Failed,
}

/// Applies again every removal in `removals`, the list [`list_solution_removals`] wrote before a
/// database backup was restored, so that the restore brings no erased **Solution** back (spec
/// #333, ADR 0017).
///
/// Every number up to the highest listed is kept taken. Each listed **Solution** the restored
/// database holds is erased as `backend solution remove` erases one, and its record written with
/// the listed date and reason. A number already recorded is skipped, so running it twice changes
/// nothing more. The whole list is read before anything changes; blank lines are skipped. It
/// logs how many removals were listed and how many Solutions were erased again.
///
/// # Errors
///
/// [`ReapplySolutionRemovalsError`]: a line that cannot be read, or the database's refusal.
pub async fn reapply_solution_removals(
    pool: &PgPool,
    removals: &str,
) -> Result<RemovalsReapplied, ReapplySolutionRemovalsError> {
    let removals = read_removals(PostKind::Solution, removals)
        .map_err(|UnreadableRemoval(line)| ReapplySolutionRemovalsError::UnreadableLine(line))?;
    let removed_again = application::reapply_removals(&PgSolutionRepository::new(pool), &removals)
        .await
        .map_err(|_| ReapplySolutionRemovalsError::Failed)?;
    let reapplied = RemovalsReapplied {
        listed: removals.len(),
        removed_again,
    };
    tracing::info!(
        listed = reapplied.listed,
        removed_again = reapplied.removed_again,
        "the removals of Solutions are applied again"
    );
    Ok(reapplied)
}
