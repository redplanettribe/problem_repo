use domain::comments::application::{
    self, CommentRemoved, HideCommentError, RemoveCommentError, UnhideCommentError, hide_comment,
    remove_comment, remove_comment_with_replies, unhide_comment,
};
use domain::comments::{NotHideable, NotShowable, Reach};
use domain::problems::{Hiding, ListedRemoval, Remover};
use domain::reports::ReportReason;
use sqlx::PgPool;
use time::{Date, OffsetDateTime};

use super::infrastructure::{PgCommentRepository, removals_since, removed};
use crate::operator_arguments::{NotADate, date_given, reason_names};
use crate::problems::{
    ListRemovalsError, RemovalsOf, RemovalsReapplied, UnreadableRemoval, post_number,
    read_removals, write_removals,
};

/// What a `backend comment` command was given cannot be read. The command reads it before it
/// connects to anything, so nothing changed.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum UnreadableCommentCommand {
    /// `--number` was not a **Comment's** number as the site writes it.
    #[error("`{0}` is not a Comment's number; write it as its address does, such as 12")]
    NotANumber(String),
    /// The `--reason` of a hide was not one of the four reasons.
    #[error("`{0}` is not a reason to hide a Comment; give one of {reasons}", reasons = reason_names())]
    UnknownReasonToHide(String),
    /// The `--reason` of a removal was not one of the four reasons.
    #[error("`{0}` is not a reason to remove a Comment; give one of {reasons}", reasons = reason_names())]
    UnknownReasonToRemove(String),
}

/// The number of a **Comment** a command was given, written as its address writes it.
fn number_given(number: &str) -> Result<i64, UnreadableCommentCommand> {
    post_number(number).ok_or_else(|| UnreadableCommentCommand::NotANumber(number.to_owned()))
}

/// What `backend comment hide --number <n> --reason <category> [--note <text>] [--with-replies]`
/// asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommentToHide {
    number: i64,
    reason: ReportReason,
    note: String,
    reach: Reach,
}

impl CommentToHide {
    /// Reads what the command was given: a number, one of the four reasons by the name a **Report**
    /// gives it, and the note, if any. The **Replies** stay in view.
    ///
    /// # Errors
    ///
    /// [`UnreadableCommentCommand`] names the first of the number and the reason it cannot read.
    pub fn read(
        number: &str,
        reason: &str,
        note: Option<&str>,
    ) -> Result<Self, UnreadableCommentCommand> {
        let number = number_given(number)?;
        let reason = ReportReason::from_name(reason)
            .ok_or_else(|| UnreadableCommentCommand::UnknownReasonToHide(reason.to_owned()))?;
        Ok(Self {
            number,
            reason,
            note: note.unwrap_or_default().to_owned(),
            reach: Reach::Alone,
        })
    }

    /// The same, with every **Reply** under it hidden too, as `--with-replies` asks.
    #[must_use]
    pub fn with_replies(self) -> Self {
        Self {
            reach: Reach::WithReplies,
            ..self
        }
    }
}

/// What `backend comment unhide --number <n> [--with-replies]` asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CommentToUnhide {
    number: i64,
    reach: Reach,
}

impl CommentToUnhide {
    /// Reads the number the command was given. The **Replies** stay as they are.
    ///
    /// # Errors
    ///
    /// [`UnreadableCommentCommand::NotANumber`] for anything else.
    pub fn read(number: &str) -> Result<Self, UnreadableCommentCommand> {
        Ok(Self {
            number: number_given(number)?,
            reach: Reach::Alone,
        })
    }

    /// The same, with every **Reply** **Hidden** together with it shown too, as `--with-replies`
    /// asks.
    #[must_use]
    pub const fn with_replies(self) -> Self {
        Self {
            reach: Reach::WithReplies,
            ..self
        }
    }
}

/// What `backend comment remove --number <n> --reason <category> [--with-replies]` asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CommentToRemove {
    number: i64,
    reason: ReportReason,
    with_replies: bool,
}

impl CommentToRemove {
    /// Reads what the command was given: a number and one of the four reasons a hide takes, by the
    /// name a **Report** gives it. The **Replies** stay.
    ///
    /// # Errors
    ///
    /// [`UnreadableCommentCommand`] names the first of the number and the reason it cannot read.
    pub fn read(number: &str, reason: &str) -> Result<Self, UnreadableCommentCommand> {
        let number = number_given(number)?;
        let reason = ReportReason::from_name(reason)
            .ok_or_else(|| UnreadableCommentCommand::UnknownReasonToRemove(reason.to_owned()))?;
        Ok(Self {
            number,
            reason,
            with_replies: false,
        })
    }

    /// The same, with every **Reply** under it removed too, as `--with-replies` asks.
    #[must_use]
    pub const fn with_replies(self) -> Self {
        Self {
            with_replies: true,
            ..self
        }
    }
}

/// Why a `backend comment` command changed nothing.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CommentCommandError {
    /// No **Comment** has the number, **Hidden** or not.
    #[error("no Comment has the number {0}; nothing changed")]
    NoComment(i64),
    /// The **Comment** was already **Removed**, by its **Member** or a maintainer, and its record
    /// and its placeholder, if it left one, stay as they were.
    #[error("Comment {0} is already Removed; nothing changed")]
    AlreadyRemoved(i64),
    /// The **Comment** was already **Hidden**, and keeps what was recorded then.
    #[error("Comment {0} is already Hidden; nothing changed")]
    AlreadyHidden(i64),
    /// The **Comment** was not **Hidden**.
    #[error("Comment {0} is not Hidden; nothing changed")]
    NotHidden(i64),
    /// The database refused; why is already in the log, and the **Comment** is as it was.
    #[error("the database refused; the Comment is as it was")]
    Failed,
}

/// Takes a **Comment** out of view now, for a maintainer acting on a **Report** (spec #480,
/// "Commands"), as [`hide_post_by_number`](crate::hide_post_by_number) does a **Post**: only its own
/// **Member** reads it from then on. The **Replies** under it stay in view unless they were asked for
/// too, and one that was already **Hidden** keeps its own reason.
///
/// It logs the number, the reason, whether a note was recorded, never the note, and how many
/// **Replies** were hidden with it. A refusal is logged by the binary with the error alone.
///
/// # Errors
///
/// [`CommentCommandError`] when no **Comment** has the number, it is already **Removed** or already
/// **Hidden**, or the database refused.
pub async fn hide_comment_by_number(
    pool: &PgPool,
    to_hide: &CommentToHide,
) -> Result<(), CommentCommandError> {
    let CommentToHide {
        number,
        reason,
        note,
        reach,
    } = to_hide;
    let hiding = Hiding::new(*reason, note, OffsetDateTime::now_utc());
    let comments = PgCommentRepository::new(pool);
    let replies = match hide_comment(&comments, *number, *reach, &hiding).await {
        Ok(replies) => replies,
        Err(HideCommentError::NotHideable(NotHideable::NoComment)) => {
            return Err(none_numbered(pool, *number).await);
        }
        Err(HideCommentError::NotHideable(NotHideable::AlreadyHidden)) => {
            return Err(CommentCommandError::AlreadyHidden(*number));
        }
        Err(HideCommentError::Repository(_)) => return Err(CommentCommandError::Failed),
    };
    tracing::info!(
        number,
        reason = hiding.reason().name(),
        noted = hiding.note().is_some(),
        replies,
        "the Comment is Hidden"
    );
    Ok(())
}

/// Shows a **Hidden** **Comment** again, so a mistaken **Report** costs nothing (spec #480,
/// "Commands"), with the **Replies** **Hidden** together with it when they were asked for. It logs the
/// number, the reason it had been hidden for and how many **Replies** came back with it.
///
/// # Errors
///
/// [`CommentCommandError`] when no **Comment** has the number, it is already **Removed**, it is not
/// **Hidden**, or the database refused.
pub async fn unhide_comment_by_number(
    pool: &PgPool,
    to_unhide: &CommentToUnhide,
) -> Result<(), CommentCommandError> {
    let CommentToUnhide { number, reach } = *to_unhide;
    let shown = match unhide_comment(&PgCommentRepository::new(pool), number, reach).await {
        Ok(shown) => shown,
        Err(UnhideCommentError::NotShowable(NotShowable::NoComment)) => {
            return Err(none_numbered(pool, number).await);
        }
        Err(UnhideCommentError::NotShowable(NotShowable::NotHidden)) => {
            return Err(CommentCommandError::NotHidden(number));
        }
        Err(UnhideCommentError::Repository(_)) => return Err(CommentCommandError::Failed),
    };
    tracing::info!(
        number,
        hidden_for = shown.hiding.reason().name(),
        replies = shown.replies,
        "the Comment is shown again"
    );
    Ok(())
}

/// Why no **Comment** has the number `number`: it was **Removed**, though a placeholder may stand in
/// its place, or the number was never given.
async fn none_numbered(pool: &PgPool, number: i64) -> CommentCommandError {
    match removed(pool, number).await {
        Ok(true) => CommentCommandError::AlreadyRemoved(number),
        Ok(false) => CommentCommandError::NoComment(number),
        Err(error) => {
            tracing::error!(%error, "cannot read whether the Comment was Removed");
            CommentCommandError::Failed
        }
    }
}

/// Erases `comment` now, for a maintainer acting on a data request or plainly illegal content
/// (spec #480, "Commands"): the same removal as its **Member's**, as a maintainer, so it removes any
/// **Comment** or **Reply**, **Hidden** or shown, posted by a **Member** or by nobody. The **Replies**
/// under it stay, under a placeholder, unless they were asked for too.
///
/// It logs the number, the reason, how many **Replies** and **Reports** went and whether a
/// placeholder stays, and never a text or a **Username**. A refusal is logged by the binary with
/// the error alone.
///
/// # Errors
///
/// [`CommentCommandError`] when no **Comment** has the number, it is already **Removed**, or the
/// database refused.
pub async fn remove_comment_by_number(
    pool: &PgPool,
    comment: &CommentToRemove,
) -> Result<(), CommentCommandError> {
    let CommentToRemove {
        number,
        reason,
        with_replies,
    } = *comment;
    let comments = PgCommentRepository::new(pool);
    let now = OffsetDateTime::now_utc();
    let removal = if with_replies {
        remove_comment_with_replies(&comments, number, reason, now).await
    } else {
        remove_comment(&comments, number, Remover::Maintainer(reason), now).await
    };
    let gone = match removal {
        Ok(CommentRemoved::Removed(gone)) => gone,
        // The use case tells only the Member a record names that they removed it already, so to a
        // maintainer a number already Removed is no Comment; the record tells which.
        Ok(CommentRemoved::AlreadyRemoved) | Err(RemoveCommentError::NoComment) => {
            return Err(none_numbered(pool, number).await);
        }
        // A maintainer is no Member, so only storage can fail here, and the adapter logged why.
        Err(RemoveCommentError::NoMember | RemoveCommentError::Repository(_)) => {
            return Err(CommentCommandError::Failed);
        }
    };
    tracing::info!(
        number,
        reason = reason.name(),
        replies = gone.replies,
        reports = gone.reports,
        placeholder = gone.leaves_placeholder,
        "a maintainer removed a Comment"
    );
    Ok(())
}

/// The day `backend comment removals --since <date>` was given, written as `YYYY-MM-DD`. The
/// command reads it before it connects to anything.
///
/// # Errors
///
/// [`NotADate`] when `since` is not a date written that way, a time included.
pub fn comment_removals_since(since: &str) -> Result<Date, NotADate> {
    date_given(since)
}

/// The list of removals of **Comments**: every one removed since the start of `since`, in UTC, one
/// per line as `comment <number> <when it was removed, RFC 3339>`, followed by ` <reason>` when a
/// maintainer removed it, from the earliest to the latest. One that went with its **Post** is there
/// too. When nothing was removed, it is empty.
///
/// The Operator saves it before restoring a database backup, beside the lists of
/// [`list_removals`](crate::list_removals) and
/// [`list_solution_removals`](crate::list_solution_removals), and hands it to
/// [`reapply_comment_removals`] afterwards. Its first word keeps any of the three commands from
/// applying another's list. It holds no text and no **Member**.
///
/// # Errors
///
/// [`ListRemovalsError`] when the database refused.
pub async fn list_comment_removals(
    pool: &PgPool,
    since: Date,
) -> Result<String, ListRemovalsError> {
    let removals = removals_since(pool, since.midnight().assume_utc())
        .await
        .map_err(|error| {
            tracing::error!(%error, "cannot read the removals");
            ListRemovalsError
        })?;
    write_removals(RemovalsOf::Comments, &removals).map_err(|error| {
        tracing::error!(%error, "cannot write when a Comment was removed");
        ListRemovalsError
    })
}

/// A line of the list `backend comment reapply-removals` was given is not one
/// [`list_comment_removals`] writes, as no line of the lists of **Problems**, of **Solutions** and of
/// departures is. It carries the line's number, counted from 1, and never what the line says.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error(
    "line {0} of the list of removals is not the word `comment`, a Comment's number, when it was \
     removed and the reason, if any"
)]
pub struct UnreadableCommentRemovals(pub usize);

/// The list of removals `backend comment reapply-removals` is given on its standard input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommentRemovals(Vec<ListedRemoval>);

impl CommentRemovals {
    /// Reads the whole list, before the command connects to anything. Blank lines are skipped.
    ///
    /// # Errors
    ///
    /// [`UnreadableCommentRemovals`] names the first line it cannot read.
    pub fn read(list: &str) -> Result<Self, UnreadableCommentRemovals> {
        read_removals(RemovalsOf::Comments, list)
            .map(Self)
            .map_err(|UnreadableRemoval(line)| UnreadableCommentRemovals(line))
    }
}

/// [`reapply_comment_removals`] could not finish: the database refused, and why is already in the
/// log. The removals before the one that failed are applied; running the command again applies the
/// rest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("the database refused; running the command again applies the rest")]
pub struct ReapplyCommentRemovalsError;

/// Applies again every removal in `removals`, the list [`list_comment_removals`] wrote before a
/// database backup was restored, so that the restore brings no erased **Comment** back (spec #480,
/// "Commands"; ADR 0017).
///
/// Every number up to the highest listed is kept taken. Each listed **Comment** the restored
/// database holds is erased as `backend comment remove` erases one, a placeholder staying while a
/// **Reply** does, and its record written with the listed date and reason. A number already recorded
/// is skipped, so running it twice changes nothing more. It logs how many removals were listed and
/// how many **Comments** were erased again.
///
/// It goes after the leaves, so that no record names a **Member** who left, and before the removals
/// of **Posts**, which would give the **Comments** still under them their own date and reason.
///
/// # Errors
///
/// [`ReapplyCommentRemovalsError`] when the database refused.
pub async fn reapply_comment_removals(
    pool: &PgPool,
    removals: &CommentRemovals,
) -> Result<RemovalsReapplied, ReapplyCommentRemovalsError> {
    let CommentRemovals(removals) = removals;
    let removed_again = application::reapply_removals(&PgCommentRepository::new(pool), removals)
        .await
        .map_err(|_| ReapplyCommentRemovalsError)?;
    let reapplied = RemovalsReapplied {
        listed: removals.len(),
        removed_again,
    };
    tracing::info!(
        listed = reapplied.listed,
        removed_again = reapplied.removed_again,
        "the removals of Comments are applied again"
    );
    Ok(reapplied)
}
