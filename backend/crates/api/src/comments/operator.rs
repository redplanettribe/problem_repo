use domain::comments::application::{
    CommentRemoved, RemoveCommentError, remove_comment, remove_comment_with_replies,
};
use domain::problems::Remover;
use domain::reports::ReportReason;
use sqlx::PgPool;
use time::OffsetDateTime;

use super::infrastructure::{PgCommentRepository, removed};
use crate::operator_arguments::reason_names;
use crate::problems::post_number;

/// What `backend comment remove` was given cannot be read. The command reads it before it connects
/// to anything, so nothing changed.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum UnreadableCommentCommand {
    /// `--number` was not a **Comment's** number as the site writes it.
    #[error("`{0}` is not a Comment's number; write it as its address does, such as 12")]
    NotANumber(String),
    /// `--reason` was not one of the four reasons.
    #[error("`{0}` is not a reason to remove a Comment; give one of {reasons}", reasons = reason_names())]
    UnknownReasonToRemove(String),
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
        let number = post_number(number)
            .ok_or_else(|| UnreadableCommentCommand::NotANumber(number.to_owned()))?;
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

/// Why `backend comment remove` changed nothing.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CommentCommandError {
    /// No **Comment** has the number, **Hidden** or not.
    #[error("no Comment has the number {0}; nothing changed")]
    NoComment(i64),
    /// The **Comment** was already **Removed**, by its **Member** or a maintainer, and its record
    /// and its placeholder, if it left one, stay as they were.
    #[error("Comment {0} is already Removed; nothing changed")]
    AlreadyRemoved(i64),
    /// The database refused; why is already in the log, and the **Comment** is as it was.
    #[error("the database refused; the Comment is as it was")]
    Failed,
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
            return Err(match removed(pool, number).await {
                Ok(true) => CommentCommandError::AlreadyRemoved(number),
                Ok(false) => CommentCommandError::NoComment(number),
                Err(error) => {
                    tracing::error!(%error, "cannot read whether the Comment was Removed");
                    CommentCommandError::Failed
                }
            });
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
