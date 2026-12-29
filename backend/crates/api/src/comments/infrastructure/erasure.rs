//! Locking a **Comment** with its **Replies**, for whatever changes what becomes of them, and erasing
//! them within a transaction: what a removal leaves of the rows, as the `domain` crate decides it,
//! and the records in `removed_comments` (ADR 0022).

use domain::comments::{
    CommentRemovalRecord, CommentState, CommentToRecord, CommentWithReplies, CommentWithStates,
    ReplyState, StoredComment,
};
use domain::members::MemberId;
use domain::problems::{Hiding, PostNumber};
use domain::reports::ReportReason;
use sqlx::PgConnection;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::problems::stored_hiding;

/// A row of `comments`, locked: a **Comment**, a **Reply** or a placeholder, without its text.
pub struct LockedComment {
    id: Uuid,
    number: i64,
    posted_by: Option<Uuid>,
    /// Null on a placeholder alone, as the table's check asks.
    written_at: Option<OffsetDateTime>,
    hidden_at: Option<OffsetDateTime>,
    hidden_reason: Option<String>,
    hidden_note: Option<String>,
    /// Whether a **Reply** was **Hidden** together with the **Comment** above it.
    hidden_with_comment: bool,
}

impl LockedComment {
    const fn is_placeholder(&self) -> bool {
        self.written_at.is_none()
    }

    /// What was recorded when it was **Hidden**, or `None` when it is not.
    pub fn hiding(&self) -> Result<Option<Hiding>, sqlx::Error> {
        stored_hiding(
            self.hidden_at,
            self.hidden_reason.clone(),
            self.hidden_note.clone(),
        )
    }

    const fn stored(&self) -> StoredComment {
        StoredComment {
            number: self.number,
            state: if self.is_placeholder() {
                CommentState::Placeholder
            } else if self.hidden_at.is_some() {
                CommentState::Hidden
            } else {
                CommentState::Shown
            },
        }
    }

    /// Whether it is a **Comment** that `poster` may remove, or a maintainer when `None`.
    pub fn is_removable_by(&self, poster: Option<MemberId>) -> bool {
        let theirs = poster.is_none_or(|poster| self.posted_by == Some(poster.as_uuid()));
        !self.is_placeholder() && theirs
    }

    /// What its record is made from, or `None` for a placeholder, which left one already.
    fn to_record(&self, post: PostNumber) -> Result<Option<CommentToRecord>, sqlx::Error> {
        let Some(written_at) = self.written_at else {
            return Ok(None);
        };
        Ok(Some(CommentToRecord {
            number: self.number,
            post,
            written_at,
            posted_by: self.posted_by.map(MemberId::new),
            hiding: self.hiding()?,
        }))
    }
}

/// A **Comment** directly under a **Post**, or a placeholder, with every **Reply** under it.
pub struct LockedWithReplies {
    comment: LockedComment,
    replies: Vec<LockedComment>,
}

impl LockedWithReplies {
    /// The one numbered `number` among them.
    pub fn numbered(&self, number: i64) -> Option<&LockedComment> {
        self.rows().find(|row| row.number == number)
    }

    /// The rows as the `domain` crate judges a removal among them.
    pub fn judged(&self) -> CommentWithReplies {
        CommentWithReplies {
            number: self.comment.number,
            placeholder: self.comment.is_placeholder(),
            replies: self.replies.iter().map(|reply| reply.number).collect(),
        }
    }

    /// The rows as the `domain` crate judges a hide of any of them, or showing it again.
    pub fn states(&self) -> CommentWithStates {
        CommentWithStates {
            comment: self.comment.stored(),
            replies: self
                .replies
                .iter()
                .map(|reply| ReplyState {
                    reply: reply.stored(),
                    hidden_with_comment: reply.hidden_with_comment,
                })
                .collect(),
        }
    }

    fn rows(&self) -> impl Iterator<Item = &LockedComment> {
        std::iter::once(&self.comment).chain(&self.replies)
    }
}

/// Locks the row numbered `number`, which is directly under its **Post**, then every **Reply**
/// under it by ascending number, until the transaction ends; or `None` when it went meanwhile.
pub async fn lock_with_replies(
    transaction: &mut PgConnection,
    number: i64,
) -> Result<Option<LockedWithReplies>, sqlx::Error> {
    let comment = sqlx::query_as!(
        LockedComment,
        "SELECT id, number, posted_by, written_at, hidden_at, hidden_reason, hidden_note,
                hidden_with_comment
         FROM comments WHERE number = $1 FOR UPDATE",
        number,
    )
    .fetch_optional(&mut *transaction)
    .await?;
    let Some(comment) = comment else {
        return Ok(None);
    };
    // A statement of its own, which starts once the lock above is had: a Reply that was being
    // written meanwhile is stored by then and is seen here, so nothing removes what it hangs from.
    let replies = sqlx::query_as!(
        LockedComment,
        "SELECT id, number, posted_by, written_at, hidden_at, hidden_reason, hidden_note,
                hidden_with_comment
         FROM comments WHERE replies_to = $1 ORDER BY number FOR UPDATE",
        comment.id,
    )
    .fetch_all(transaction)
    .await?;
    Ok(Some(LockedWithReplies { comment, replies }))
}

/// What an erasure did beside the records and the rows it was asked for.
pub struct Erased {
    /// How many **Reports** went.
    pub reports: u64,
    /// Whether the **Comment** became a placeholder.
    pub leaves_placeholder: bool,
}

/// Removes the ones of `rows`, under `post`, whose numbers `removed` holds, at `removed_at`, for
/// `reason` when a maintainer does: a record of each is stored, their **Reports** go, and of their
/// rows stays what [`CommentWithReplies::after_removing`] says. A placeholder is not removed again.
pub async fn erase(
    transaction: &mut PgConnection,
    post: PostNumber,
    rows: &LockedWithReplies,
    removed: &[i64],
    reason: Option<ReportReason>,
    removed_at: OffsetDateTime,
) -> Result<Erased, sqlx::Error> {
    let mut ids = Vec::with_capacity(removed.len());
    for row in rows.rows().filter(|row| removed.contains(&row.number)) {
        let Some(comment) = row.to_record(post)? else {
            continue;
        };
        let record = CommentRemovalRecord::new(&comment, reason, removed_at);
        store_record(transaction, &record).await?;
        ids.push(row.id);
    }
    // By themselves rather than through the reference, which a placeholder's row would keep.
    let reports = sqlx::query!("DELETE FROM reports WHERE comment_id = ANY($1)", &ids)
        .execute(&mut *transaction)
        .await?
        .rows_affected();
    let left = rows.judged().after_removing(removed);
    if let Some(number) = left.placeholder {
        sqlx::query!(
            "UPDATE comments
             SET text = NULL, posted_by = NULL, written_at = NULL, edited_at = NULL,
                 hidden_at = NULL, hidden_reason = NULL, hidden_note = NULL
             WHERE number = $1",
            number,
        )
        .execute(&mut *transaction)
        .await?;
    }
    // One statement, so the reference of a Reply to the row above it is checked once both went.
    sqlx::query!("DELETE FROM comments WHERE number = ANY($1)", &left.gone)
        .execute(transaction)
        .await?;
    Ok(Erased {
        reports,
        leaves_placeholder: left.placeholder.is_some(),
    })
}

async fn store_record(
    transaction: &mut PgConnection,
    record: &CommentRemovalRecord,
) -> Result<(), sqlx::Error> {
    let hide = record.hide();
    sqlx::query!(
        "INSERT INTO removed_comments
             (number, post_kind, post_number, written_at, removed_at, posted_by, removed_reason,
              hidden_at, hidden_reason)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)",
        record.number(),
        record.post().kind.name(),
        record.post().number,
        record.written_at(),
        record.removed_at(),
        record.posted_by().map(|poster| poster.as_uuid()),
        record.removed_reason().map(ReportReason::name),
        hide.map(|hide| hide.hidden_at),
        hide.map(|hide| hide.reason.name()),
    )
    .execute(transaction)
    .await?;
    Ok(())
}

/// Whether a record still names `member_id` as who posted the **Removed** **Comment** numbered
/// `number`: they removed it, or a maintainer did, while a cap may still count it.
pub async fn removed_by(
    connection: &mut PgConnection,
    number: i64,
    member_id: MemberId,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM removed_comments WHERE number = $1 AND posted_by = $2)
               AS "removed!""#,
        number,
        member_id.as_uuid(),
    )
    .fetch_one(connection)
    .await
}

/// Whether the **Comment** numbered `number` was **Removed**, whoever removed it, so that a
/// maintainer's command tells one already removed from a number never given.
pub async fn removed<'e>(
    executor: impl sqlx::PgExecutor<'e>,
    number: i64,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM removed_comments WHERE number = $1) AS "removed!""#,
        number,
    )
    .fetch_one(executor)
    .await
}
