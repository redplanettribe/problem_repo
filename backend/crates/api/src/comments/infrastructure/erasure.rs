//! Locking a **Comment** with its **Replies**, for whatever changes what becomes of them, and erasing
//! them within a transaction: what a removal leaves of the rows and of the **Votes** on them, as the
//! `domain` crate decides it, and the records in `removed_comments` (ADR 0022). So go every one
//! under a **Post** within the transaction that removes it, which the feature of that **Post** owns,
//! and every one of a **Member** who asks for it within the one in which they leave, which the
//! Members feature owns.

use std::collections::HashMap;

use domain::comments::{
    CommentRemovalRecord, CommentState, CommentToRecord, CommentWithReplies, CommentWithStates,
    ReplyState, StoredComment,
};
use domain::members::MemberId;
use domain::problems::{Hiding, ListedRemoval, PostId, PostKind, PostNumber, RemovalRecord};
use domain::reports::ReportReason;
use sqlx::{PgConnection, PgPool};
use time::OffsetDateTime;
use uuid::Uuid;

use super::comment_repository::{post_columns, post_numbered};
use crate::problems::{listed_removal, stored_hiding};

/// A row of `comments`, locked: a **Comment**, a **Reply** or a placeholder, without its text.
pub struct LockedComment {
    id: Uuid,
    number: i64,
    /// The row a **Reply** hangs under, null for one directly under its **Post**.
    replies_to: Option<Uuid>,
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
        "SELECT id, number, replies_to, posted_by, written_at, hidden_at, hidden_reason,
                hidden_note, hidden_with_comment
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
        "SELECT id, number, replies_to, posted_by, written_at, hidden_at, hidden_reason,
                hidden_note, hidden_with_comment
         FROM comments WHERE replies_to = $1 ORDER BY number FOR UPDATE",
        comment.id,
    )
    .fetch_all(transaction)
    .await?;
    Ok(Some(LockedWithReplies { comment, replies }))
}

/// Locks the rows of the **Members** whom the records of a removal of `post` will name, whoever
/// posted it and whoever wrote a **Comment** under it, until the transaction ends. It goes before the
/// lock on the **Post**.
///
/// Storing a record that names a **Member** waits while they are leaving, which in turn waits for the
/// **Posts** they commented under: locked first, the two never wait for each other. No stronger, so
/// that they may write meanwhile. The caller must hold no **Member** in a way that this waits for,
/// or two who remove **Posts** the other commented under would wait for each other. One who first
/// commented between this and the lock on the **Post** is not locked here; should they be leaving at
/// that very moment, the database refuses one of the two and nothing is half done.
pub async fn lock_members_recorded_with(
    transaction: &mut PgConnection,
    post: PostNumber,
) -> Result<(), sqlx::Error> {
    let (problem, solution) = match post.kind {
        PostKind::Problem => (Some(post.number), None),
        PostKind::Solution => (None, Some(post.number)),
    };
    sqlx::query!(
        "SELECT FROM members
         WHERE id IN (
             SELECT posted_by FROM problems WHERE number = $1
             UNION ALL
             SELECT posted_by FROM solutions WHERE number = $2
             UNION ALL
             SELECT posted_by FROM comments
             WHERE problem_id = (SELECT id FROM problems WHERE number = $1)
                OR solution_id = (SELECT id FROM solutions WHERE number = $2)
         )
         ORDER BY id FOR KEY SHARE",
        problem,
        solution,
    )
    .execute(transaction)
    .await?;
    Ok(())
}

/// What went from under a **Post** that was **Removed**.
pub struct ErasedUnderPost {
    /// How many **Comments** went, **Replies** and **Hidden** ones included, and no placeholder.
    pub comments: u64,
    /// How many **Reports** about them went.
    pub reports: u64,
}

/// Erases every **Comment** under the **Post** `post_id`, whoever posted it, with the removal that
/// `record` is of: each leaves a record of its own with the date and the reason of that one, and a
/// placeholder, which left one already, goes with them. The caller holds the lock on the **Post**,
/// so that nobody writes there meanwhile, and before it that of [`lock_members_recorded_with`].
pub async fn erase_comments_under(
    transaction: &mut PgConnection,
    post_id: Uuid,
    record: &RemovalRecord,
) -> Result<ErasedUnderPost, sqlx::Error> {
    let kind = record.kind();
    let threads = lock_all_under(transaction, PostId { kind, id: post_id }).await?;
    let numbers: Vec<i64> = threads
        .iter()
        .flat_map(LockedWithReplies::rows)
        .map(|row| row.number)
        .collect();
    let number = record.number();
    let erased = erase(
        transaction,
        PostNumber { kind, number },
        &threads,
        &numbers,
        record.removed_reason(),
        record.removed_at(),
    )
    .await?;
    Ok(ErasedUnderPost {
        comments: erased.comments,
        reports: erased.reports,
    })
}

/// Locks every row under `post` by ascending number, until the transaction ends, and answers each
/// one directly under it with its **Replies**.
async fn lock_all_under(
    transaction: &mut PgConnection,
    post: PostId,
) -> Result<Vec<LockedWithReplies>, sqlx::Error> {
    let (problem_id, solution_id) = post_columns(post);
    let rows = sqlx::query_as!(
        LockedComment,
        "SELECT id, number, replies_to, posted_by, written_at, hidden_at, hidden_reason,
                hidden_note, hidden_with_comment
         FROM comments WHERE problem_id = $1 OR solution_id = $2
         ORDER BY number FOR UPDATE",
        problem_id,
        solution_id,
    )
    .fetch_all(transaction)
    .await?;
    Ok(with_their_replies(rows))
}

/// Each one of `rows` directly under its **Post**, with those of its **Replies** that are in `rows`.
fn with_their_replies(rows: Vec<LockedComment>) -> Vec<LockedWithReplies> {
    let mut directly_under = Vec::new();
    let mut replies: HashMap<Uuid, Vec<LockedComment>> = HashMap::new();
    for row in rows {
        match row.replies_to {
            Some(above) => replies.entry(above).or_default().push(row),
            None => directly_under.push(row),
        }
    }
    directly_under
        .into_iter()
        .map(|comment| LockedWithReplies {
            replies: replies.remove(&comment.id).unwrap_or_default(),
            comment,
        })
        .collect()
}

/// Removes every **Comment** and **Reply** of the **Member** `member_id` at `removed_at`, **Hidden**
/// ones and those under a **Hidden** **Post** included, as their own removal of each would, but all at
/// once: one whose only **Replies** are theirs leaves no placeholder. The caller, who erases the
/// Member, holds the locks on them and, by `lock_posts_of`, on the **Posts**, and forgets by
/// `forget_who_commented` whom the records name.
pub async fn erase_comments_of(
    transaction: &mut PgConnection,
    member_id: MemberId,
    removed_at: OffsetDateTime,
) -> Result<(), sqlx::Error> {
    let threads = lock_threads_with(transaction, member_id).await?;
    // At once, since each thread is erased by itself and the Votes they cast go after them all. A
    // placeholder goes with its last Reply, and may hold some after a rollback.
    let may_go: Vec<Uuid> = threads
        .iter()
        .flat_map(LockedWithReplies::rows)
        .filter(|row| row.is_placeholder() || row.posted_by == Some(member_id.as_uuid()))
        .map(|row| row.id)
        .collect();
    lock_votes(transaction, &may_go, Some(member_id)).await?;
    let posts = posts_of(transaction, &threads).await?;
    for thread in threads {
        let post = *posts
            .get(&thread.comment.id)
            .ok_or(sqlx::Error::RowNotFound)?;
        let theirs: Vec<i64> = thread
            .rows()
            .filter(|row| row.posted_by == Some(member_id.as_uuid()))
            .map(|row| row.number)
            .collect();
        erase(transaction, post, &[thread], &theirs, None, removed_at).await?;
    }
    Ok(())
}

/// Locks every **Vote** on the rows `comment_ids`, and every one cast by `cast_by`, until the
/// transaction ends.
///
/// In the order of their key: the **Votes** of one **Member** are on **Comments** of many, so a leave,
/// or a maintainer's removal of theirs, and the removal of a **Comment** at once may both take some,
/// and two that each held one the other waits for would deadlock.
pub async fn lock_votes(
    transaction: &mut PgConnection,
    comment_ids: &[Uuid],
    cast_by: Option<MemberId>,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "SELECT FROM comment_votes WHERE comment_id = ANY($1) OR member_id = $2
         ORDER BY comment_id, member_id FOR UPDATE",
        comment_ids,
        cast_by.map(|member_id| member_id.as_uuid()),
    )
    .execute(transaction)
    .await?;
    Ok(())
}

/// Locks every **Comment** of the **Member** `member_id`, the row above each **Reply** of theirs and
/// every **Reply** beside or under them, whoever wrote it, by ascending number until the transaction
/// ends.
async fn lock_threads_with(
    transaction: &mut PgConnection,
    member_id: MemberId,
) -> Result<Vec<LockedWithReplies>, sqlx::Error> {
    let rows = sqlx::query_as!(
        LockedComment,
        "WITH threads AS (
             SELECT coalesce(replies_to, id) AS id FROM comments WHERE posted_by = $1
         )
         SELECT id, number, replies_to, posted_by, written_at, hidden_at, hidden_reason,
                hidden_note, hidden_with_comment
         FROM comments
         WHERE id IN (
             SELECT id FROM threads
             UNION ALL
             SELECT reply.id FROM comments AS reply JOIN threads ON reply.replies_to = threads.id
         )
         ORDER BY number FOR UPDATE",
        member_id.as_uuid(),
    )
    .fetch_all(transaction)
    .await?;
    Ok(with_their_replies(rows))
}

/// The **Post** each of `threads` is under, by the id of the row directly under it.
async fn posts_of(
    connection: &mut PgConnection,
    threads: &[LockedWithReplies],
) -> Result<HashMap<Uuid, PostNumber>, sqlx::Error> {
    let ids: Vec<Uuid> = threads.iter().map(|thread| thread.comment.id).collect();
    let rows = sqlx::query!(
        r#"SELECT comments.id AS "id!", problems.number AS "problem?", solutions.number AS "solution?"
           FROM comments
           LEFT JOIN problems ON problems.id = comments.problem_id
           LEFT JOIN solutions ON solutions.id = comments.solution_id
           WHERE comments.id = ANY($1)"#,
        &ids,
    )
    .fetch_all(connection)
    .await?;
    Ok(rows
        .into_iter()
        .filter_map(|row| {
            let post = post_numbered(row.problem, row.solution)?;
            Some((row.id, post))
        })
        .collect())
}

/// What an erasure did.
pub struct Erased {
    /// How many **Comments** were **Removed**, each of which left a record.
    pub comments: u64,
    /// How many **Reports** went.
    pub reports: u64,
    /// Whether a **Comment** became a placeholder.
    pub leaves_placeholder: bool,
}

/// Removes the ones of `threads`, under `post`, whose numbers `removed` holds, at `removed_at`, for
/// `reason` when a maintainer does: a record of each is stored, their **Reports** go, and of their
/// rows and their **Votes** stays what [`CommentWithReplies::after_removing`] says. A placeholder is
/// not removed again.
pub async fn erase(
    transaction: &mut PgConnection,
    post: PostNumber,
    threads: &[LockedWithReplies],
    removed: &[i64],
    reason: Option<ReportReason>,
    removed_at: OffsetDateTime,
) -> Result<Erased, sqlx::Error> {
    let mut ids = Vec::with_capacity(removed.len());
    let mut placeholders = Vec::new();
    let mut gone = Vec::with_capacity(removed.len());
    let mut votes_gone = Vec::with_capacity(removed.len());
    for thread in threads {
        for row in thread.rows().filter(|row| removed.contains(&row.number)) {
            let Some(comment) = row.to_record(post)? else {
                continue;
            };
            let record = CommentRemovalRecord::new(&comment, reason, removed_at);
            store_record(transaction, &record).await?;
            ids.push(row.id);
        }
        let left = thread.judged().after_removing(removed);
        placeholders.extend(left.placeholder);
        gone.extend(left.gone);
        let voted = left.votes_gone.iter();
        votes_gone.extend(voted.filter_map(|number| Some(thread.numbered(*number)?.id)));
    }
    lock_votes(transaction, &votes_gone, None).await?;
    sqlx::query!(
        "DELETE FROM comment_votes WHERE comment_id = ANY($1)",
        &votes_gone
    )
    .execute(&mut *transaction)
    .await?;
    // By themselves rather than through the reference, which a placeholder's row would keep.
    let reports = sqlx::query!("DELETE FROM reports WHERE comment_id = ANY($1)", &ids)
        .execute(&mut *transaction)
        .await?
        .rows_affected();
    sqlx::query!(
        "UPDATE comments
         SET text = NULL, posted_by = NULL, written_at = NULL, edited_at = NULL,
             hidden_at = NULL, hidden_reason = NULL, hidden_note = NULL
         WHERE number = ANY($1)",
        &placeholders,
    )
    .execute(&mut *transaction)
    .await?;
    // One statement, so the reference of a Reply to the row above it is checked once both went.
    sqlx::query!("DELETE FROM comments WHERE number = ANY($1)", &gone)
        .execute(transaction)
        .await?;
    Ok(Erased {
        comments: ids.len() as u64,
        reports,
        leaves_placeholder: !placeholders.is_empty(),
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
/// maintainer's command tells one already removed from a number never given, and a removal applied
/// again after a restore skips one already recorded.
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

/// The removal of every **Comment** **Removed** at or after `since`, from the earliest to the latest,
/// those that went with their **Post** included, as the list of removals carries it. The records are
/// never deleted, so it reaches as far back as `since` asks.
pub async fn removals_since(
    pool: &PgPool,
    since: OffsetDateTime,
) -> Result<Vec<ListedRemoval>, sqlx::Error> {
    let removals = sqlx::query!(
        "SELECT number, removed_at, removed_reason FROM removed_comments
         WHERE removed_at >= $1
         ORDER BY removed_at, number",
        since,
    )
    .fetch_all(pool)
    .await?;
    removals
        .into_iter()
        .map(|removal| listed_removal(removal.number, removal.removed_at, removal.removed_reason))
        .collect()
}
