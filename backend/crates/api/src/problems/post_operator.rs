use domain::problems::application::{HidePostError, UnhidePostError, hide_post, unhide_post};
use domain::problems::{Hiding, PostKind, PostNumber};
use domain::reports::ReportReason;
use sqlx::PgPool;
use time::OffsetDateTime;

use super::http::post_number;
use super::infrastructure::PgPostRepository;
use crate::operator_arguments::reason_names;

/// What `hide` or `unhide` of `backend problem` or `backend solution` was given cannot be read.
/// The command reads it before it connects to anything, so nothing changed.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum UnreadablePostCommand {
    /// `--number` was not the number of a **Post** of the kind as the site writes it.
    #[error(
        "`{1}` is not a {kind}'s number; write it as its address does, such as 12",
        kind = .0.term()
    )]
    NotANumber(PostKind, String),
    /// `--reason` was not one of the four reasons.
    #[error(
        "`{1}` is not a reason to hide a {kind}; give one of {reasons}",
        kind = .0.term(),
        reasons = reason_names()
    )]
    UnknownReason(PostKind, String),
}

/// The **Post** of `kind` whose number a command was given, written as its address writes it
/// (ADR 0018).
///
/// # Errors
///
/// [`UnreadablePostCommand::NotANumber`] for anything else.
pub fn post_number_given(
    kind: PostKind,
    number: &str,
) -> Result<PostNumber, UnreadablePostCommand> {
    post_number(number)
        .map(|number| PostNumber { kind, number })
        .ok_or_else(|| UnreadablePostCommand::NotANumber(kind, number.to_owned()))
}

/// What `hide --number <n> --reason <category> [--note <text>]` asks for, of `backend problem`
/// or of `backend solution`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PostToHide {
    post: PostNumber,
    reason: ReportReason,
    note: String,
}

impl PostToHide {
    /// Reads what the command about a **Post** of `kind` was given: a number, one of the four
    /// reasons by the name a **Report** gives it, and the note, if any.
    ///
    /// # Errors
    ///
    /// [`UnreadablePostCommand`] names the first of the number and the reason it cannot read.
    pub fn read(
        kind: PostKind,
        number: &str,
        reason: &str,
        note: Option<&str>,
    ) -> Result<Self, UnreadablePostCommand> {
        let post = post_number_given(kind, number)?;
        let reason = ReportReason::from_name(reason)
            .ok_or_else(|| UnreadablePostCommand::UnknownReason(kind, reason.to_owned()))?;
        Ok(Self {
            post,
            reason,
            note: note.unwrap_or_default().to_owned(),
        })
    }
}

/// Why `hide` or `unhide` of `backend problem` or `backend solution` changed nothing.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PostCommandError {
    /// No **Post** of the kind has the number, **Hidden** or not.
    #[error("no {} has the number {}; nothing changed", .0.kind.term(), .0.number)]
    NoPost(PostNumber),
    /// The **Post** was already **Hidden**, and keeps what was recorded then.
    #[error("{} {} is already Hidden; nothing changed", .0.kind.term(), .0.number)]
    AlreadyHidden(PostNumber),
    /// The **Post** was not **Hidden**.
    #[error("{} {} is not Hidden; nothing changed", .0.kind.term(), .0.number)]
    NotHidden(PostNumber),
    /// The database refused; why is already in the log, and the **Post** is as it was.
    #[error("the database refused; the {} is as it was", .0.term())]
    Failed(PostKind),
}

/// Takes a **Post** out of view now, for a maintainer acting on a **Report** (spec #202, spec
/// #333): it records when, why and the note, and from then on the **Post** answers like one that
/// never existed (ADR 0018) to everyone but its poster, and is in no list but their own **Public
/// page**.
///
/// It logs the number, the reason and only whether a note was recorded, which a blank one is
/// not: the note is for maintainers, and may quote what the **Post** said. A refusal is logged by
/// the binary with the error alone.
///
/// # Errors
///
/// [`PostCommandError`] when no **Post** of the kind has the number, it is already **Hidden**, or
/// the database refused.
pub async fn hide_post_by_number(
    pool: &PgPool,
    to_hide: &PostToHide,
) -> Result<(), PostCommandError> {
    let hiding = Hiding::new(to_hide.reason, &to_hide.note, OffsetDateTime::now_utc());
    let post = to_hide.post;
    hide_post(&PgPostRepository::new(pool), post, &hiding)
        .await
        .map_err(|error| match error {
            HidePostError::NoPost => PostCommandError::NoPost(post),
            HidePostError::AlreadyHidden => PostCommandError::AlreadyHidden(post),
            HidePostError::Repository(_) => PostCommandError::Failed(post.kind),
        })?;
    tracing::info!(
        number = post.number,
        reason = hiding.reason().name(),
        noted = hiding.note().is_some(),
        "the {} is Hidden",
        post.kind.term()
    );
    Ok(())
}

/// Shows `post`, a **Hidden** one, again, so a mistaken **Report** costs nothing (spec #202, spec
/// #333): what was recorded when it was hidden is cleared, and it is back at its address and in
/// every list. Answers the name of the reason it had been hidden for, and logs it with the number.
///
/// # Errors
///
/// [`PostCommandError`] when no **Post** of the kind has the number, it is not **Hidden**, or the
/// database refused.
pub async fn unhide_post_by_number(
    pool: &PgPool,
    post: PostNumber,
) -> Result<&'static str, PostCommandError> {
    let hiding = unhide_post(&PgPostRepository::new(pool), post)
        .await
        .map_err(|error| match error {
            UnhidePostError::NoPost => PostCommandError::NoPost(post),
            UnhidePostError::NotHidden => PostCommandError::NotHidden(post),
            UnhidePostError::Repository(_) => PostCommandError::Failed(post.kind),
        })?;
    let hidden_for = hiding.reason().name();
    tracing::info!(
        number = post.number,
        hidden_for,
        "the {} is shown again",
        post.kind.term()
    );
    Ok(hidden_for)
}
