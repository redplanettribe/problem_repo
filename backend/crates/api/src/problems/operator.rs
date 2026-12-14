use domain::problems::application::{
    self, HideProblemError, ProblemRemoved, RemoveProblemError, RemovedProblem, UnhideProblemError,
    hide_problem, remove_problem, unhide_problem,
};
use domain::problems::{Hiding, ListedRemoval, Remover};
use domain::reports::ReportReason;
use sqlx::PgPool;
use time::format_description::well_known::Rfc3339;
use time::{Date, OffsetDateTime};

use super::http::problem_number;
use super::infrastructure::{PgProblemRepository, removals_since, removed};
use crate::images::StoreAdapter;
use crate::operator_arguments::{NotADate, date_given, reason_names};

/// What `backend problem hide`, `backend problem unhide` or `backend problem remove` was given
/// cannot be read. The command reads it before it connects to anything, so nothing changed.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum UnreadableProblemCommand {
    /// `--number` was not a **Problem's** number as the site writes it.
    #[error("`{0}` is not a Problem's number; write it as its address does, such as 12")]
    NotANumber(String),
    /// `--reason` was not one of the four reasons.
    #[error("`{0}` is not a reason to hide a Problem; give one of {reasons}", reasons = reason_names())]
    UnknownReason(String),
    /// `--reason` of `backend problem remove` was not one of the four reasons.
    #[error("`{0}` is not a reason to remove a Problem; give one of {reasons}", reasons = reason_names())]
    UnknownReasonToRemove(String),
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

/// What `backend problem remove --number <n> --reason <category>` asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProblemToRemove {
    number: i64,
    reason: ReportReason,
}

impl ProblemToRemove {
    /// Reads what the command was given: a number and one of the four reasons a hide takes,
    /// by the name a **Report** gives it.
    ///
    /// # Errors
    ///
    /// [`UnreadableProblemCommand`] names the first of the number and the reason it cannot
    /// read.
    pub fn read(number: &str, reason: &str) -> Result<Self, UnreadableProblemCommand> {
        let number = problem_number_given(number)?;
        let reason = ReportReason::from_name(reason)
            .ok_or_else(|| UnreadableProblemCommand::UnknownReasonToRemove(reason.to_owned()))?;
        Ok(Self { number, reason })
    }

    /// The number of the **Problem** to remove.
    #[must_use]
    pub const fn number(&self) -> i64 {
        self.number
    }

    /// The name of the reason it is removed for.
    #[must_use]
    pub const fn reason(&self) -> &'static str {
        self.reason.name()
    }
}

/// Why `backend problem hide`, `backend problem unhide` or `backend problem remove` changed
/// nothing.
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
    /// The **Problem** was already **Removed**, by its poster or a maintainer, and its record
    /// stays as it was.
    #[error("Problem {0} is already Removed; nothing changed")]
    AlreadyRemoved(i64),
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

/// Erases `problem` now, for a maintainer acting on a data request or plainly illegal content
/// (spec #249): the same use case as "Sí, eliminar", as a maintainer, so it removes any
/// **Problem**, **Hidden** or shown, posted by a **Member** or by nobody. The record keeps the
/// reason, and the hide's date and reason when it was **Hidden**; it names the poster as a
/// removal by them would, so the **Problem** still counts toward their caps. Its **Images** go
/// with it, their objects deleted from `store` at once. Answers how many **Votes** and
/// **Reports** went with it, and the keys of its Images.
///
/// It logs the number, the reason and those counts, and never the **Problem's** text: the log
/// is not a copy of what was erased. A refusal is logged by the binary with the error alone.
///
/// # Errors
///
/// [`ProblemCommandError`] when no **Problem** has the number, it is already **Removed**, or
/// the database refused.
pub async fn remove_problem_by_number(
    pool: &PgPool,
    store: &StoreAdapter,
    problem: &ProblemToRemove,
) -> Result<RemovedProblem, ProblemCommandError> {
    let number = problem.number();
    let remover = Remover::Maintainer(problem.reason);
    let removal = remove_problem(
        &PgProblemRepository::new(pool),
        store,
        number,
        remover,
        OffsetDateTime::now_utc(),
    )
    .await;
    let removed = match removal {
        Ok(ProblemRemoved::Removed(removed)) => removed,
        // The use case tells only the Member a record names that they removed it already, so
        // to a maintainer a number already Removed is no Problem; the record tells which.
        Ok(ProblemRemoved::AlreadyRemoved) | Err(RemoveProblemError::NoProblem) => {
            return Err(match removed(pool, number).await {
                Ok(true) => ProblemCommandError::AlreadyRemoved(number),
                Ok(false) => ProblemCommandError::NoProblem(number),
                Err(error) => {
                    tracing::error!(%error, "cannot read whether the Problem was Removed");
                    ProblemCommandError::Failed
                }
            });
        }
        // A maintainer is no Member, so only storage can fail here, and the adapter logged why.
        Err(RemoveProblemError::NoMember | RemoveProblemError::Repository(_)) => {
            return Err(ProblemCommandError::Failed);
        }
    };
    tracing::info!(
        number,
        reason = problem.reason(),
        votes = removed.votes,
        reports = removed.reports,
        images = removed.images.len(),
        "a maintainer removed a Problem"
    );
    Ok(removed)
}

/// The day `backend problem removals --since <date>` was given, written as `YYYY-MM-DD`. The
/// command reads it before it connects to anything.
///
/// # Errors
///
/// [`NotADate`] when `since` is not a date written that way, a time included.
pub fn problem_removals_since(since: &str) -> Result<Date, NotADate> {
    date_given(since)
}

/// `backend problem removals` could not read the records. Why is already in the log.
#[derive(Debug, thiserror::Error)]
#[error("the removals could not be read")]
pub struct ListRemovalsError;

/// The list of removals: every **Problem** removed since the start of `since`, in UTC, one
/// per line as `<number> <when it was removed, RFC 3339>`, followed by ` <reason>` when a
/// maintainer removed it, from the earliest to the latest. When nothing was removed, it is
/// empty.
///
/// The Operator saves it before restoring a database backup, and hands it to
/// [`reapply_removals`] afterwards (spec #249, ADR 0017). It is read from the database that is
/// about to be replaced, since the backup holds no record of the removals made after it was
/// taken. The records are never deleted, so the list reaches as far back as `since` asks.
///
/// # Errors
///
/// [`ListRemovalsError`] when the database refused.
pub async fn list_removals(pool: &PgPool, since: Date) -> Result<String, ListRemovalsError> {
    let removals = removals_since(pool, since.midnight().assume_utc())
        .await
        .map_err(|error| {
            tracing::error!(%error, "cannot read the removals");
            ListRemovalsError
        })?;
    let mut list = String::new();
    for removal in removals {
        let removed_at = removal.removed_at.format(&Rfc3339).map_err(|error| {
            tracing::error!(%error, "cannot write when a Problem was removed");
            ListRemovalsError
        })?;
        list.push_str(&format!("{} {removed_at}", removal.number));
        if let Some(reason) = removal.reason {
            list.push_str(&format!(" {}", reason.name()));
        }
        list.push('\n');
    }
    Ok(list)
}

/// What [`reapply_removals`] did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RemovalsReapplied {
    /// How many removals the list held.
    pub listed: usize,
    /// How many of them named a **Problem** the restored backup had brought back, which is
    /// erased again.
    pub removed_again: usize,
}

/// Why [`reapply_removals`] could not finish.
#[derive(Debug, thiserror::Error)]
pub enum ReapplyRemovalsError {
    /// A line of the list of removals is not a number, a space and an RFC 3339 time, followed
    /// by a space and a reason or by nothing. Nothing changed.
    #[error(
        "line {0} of the list of removals is not a Problem's number, when it was removed and \
         the reason, if any"
    )]
    UnreadableLine(usize),
    /// The database refused; why is already in the log. The removals before the one that
    /// failed are applied; running the command again applies the rest.
    #[error("the database refused; running the command again applies the rest")]
    Failed,
}

/// Applies again every removal in `removals`, the list [`list_removals`] wrote before a
/// database backup was restored, so that the restore brings no erased **Problem** back
/// (spec #249, ADR 0017).
///
/// Every number up to the highest listed is kept taken, so a new **Problem** cannot take a
/// **Removed** one's number. Each listed Problem the restored database holds is erased with its
/// **Votes** and **Reports**, as `backend problem remove` erases one, and its record written
/// with the listed date and reason. A number already recorded is skipped, so running it twice
/// changes nothing more. The whole list is read before anything changes; blank lines are
/// skipped. It logs nothing itself: the binary logs the counts it answers.
///
/// # Errors
///
/// [`ReapplyRemovalsError`]: a line that cannot be read, or the database's refusal.
pub async fn reapply_removals(
    pool: &PgPool,
    removals: &str,
) -> Result<RemovalsReapplied, ReapplyRemovalsError> {
    let removals = read_removals(removals)?;
    let removed_again = application::reapply_removals(&PgProblemRepository::new(pool), &removals)
        .await
        .map_err(|_| ReapplyRemovalsError::Failed)?;
    Ok(RemovalsReapplied {
        listed: removals.len(),
        removed_again,
    })
}

/// Every removal of the list, in its order.
fn read_removals(list: &str) -> Result<Vec<ListedRemoval>, ReapplyRemovalsError> {
    let lines = list.lines().enumerate();
    lines
        .filter(|(_, line)| !line.trim().is_empty())
        .map(|(index, line)| {
            read_removal(line).ok_or(ReapplyRemovalsError::UnreadableLine(index + 1))
        })
        .collect()
}

/// The removal a line of the list holds, or `None` when it is not one.
fn read_removal(line: &str) -> Option<ListedRemoval> {
    let mut fields = line.split_whitespace();
    let number = problem_number(fields.next()?)?;
    let removed_at = OffsetDateTime::parse(fields.next()?, &Rfc3339).ok()?;
    let reason = match fields.next() {
        Some(reason) => Some(ReportReason::from_name(reason)?),
        None => None,
    };
    if fields.next().is_some() {
        return None;
    }
    Some(ListedRemoval {
        number,
        removed_at,
        reason,
    })
}
