//! What happens to every **Comment** of a **Member** at once, within a transaction the Members
//! feature owns: the block that hides them (ADR 0020), and the leave after which they are posted by
//! nobody (ADR 0017). A leave that removes them instead does it through `erasure`, between the locks
//! taken here and forgetting who posted what is left.
//!
//! And what deletes every **Vote** a **Member** cast on a **Comment**, for that leave and for the
//! maintainer's removal of their **Votes**, whose transaction the Problems feature owns.

use domain::members::MemberId;
use domain::problems::Hiding;
use sqlx::PgConnection;

use super::erasure::lock_votes;

/// Locks every **Post** that the **Member** `member_id` posted or wrote a **Comment** under,
/// **Hidden** or not, until the transaction ends. It goes before [`hide_comments_of`],
/// `erase_comments_of` and [`forget_who_commented`], and before the caller writes on the **Posts** of the Member, which is
/// why theirs are locked here too.
///
/// All at once, the **Problems** before the **Solutions** and each by ascending number, so that two
/// blocks or leaves at the same moment never wait for each other. The caller holds the lock on the
/// Member, so that no **Comment** of theirs is stored under another **Post** meanwhile.
pub async fn lock_posts_of(
    transaction: &mut PgConnection,
    member_id: MemberId,
) -> Result<(), sqlx::Error> {
    // As strong as the hide of a Post takes: one made stronger later is one more to wait for.
    sqlx::query!(
        "SELECT FROM problems
         WHERE posted_by = $1 OR id IN (SELECT problem_id FROM comments WHERE posted_by = $1)
         ORDER BY number FOR NO KEY UPDATE",
        member_id.as_uuid(),
    )
    .execute(&mut *transaction)
    .await?;
    sqlx::query!(
        "SELECT FROM solutions
         WHERE posted_by = $1 OR id IN (SELECT solution_id FROM comments WHERE posted_by = $1)
         ORDER BY number FOR NO KEY UPDATE",
        member_id.as_uuid(),
    )
    .execute(transaction)
    .await?;
    Ok(())
}

/// Records `hiding` on every **Comment** and **Reply** the **Member** `member_id` wrote that is not
/// **Hidden** yet, and answers how many. The caller holds the locks on the Member and, by
/// [`lock_posts_of`], on the **Posts**.
///
/// Each is **Hidden** for itself, a **Reply** under their own **Comment** too, so each is shown again
/// by its own number. The **Replies** of other **Members** stay as they are.
pub async fn hide_comments_of(
    transaction: &mut PgConnection,
    member_id: MemberId,
    hiding: &Hiding,
) -> Result<u64, sqlx::Error> {
    // By ascending number, the order of every write on Comments (spec #480), which an UPDATE by
    // itself does not promise.
    let numbers = sqlx::query_scalar!(
        "SELECT number FROM comments WHERE posted_by = $1 AND hidden_at IS NULL
         ORDER BY number FOR UPDATE",
        member_id.as_uuid(),
    )
    .fetch_all(&mut *transaction)
    .await?;
    let hidden = sqlx::query!(
        "UPDATE comments SET hidden_at = $2, hidden_reason = $3, hidden_note = $4
         WHERE number = ANY($1)",
        &numbers,
        hiding.hidden_at(),
        hiding.reason().name(),
        hiding.note(),
    )
    .execute(transaction)
    .await?;
    Ok(hidden.rows_affected())
}

/// Leaves every **Comment** and **Reply** the **Member** `member_id` wrote as posted by nobody, and
/// so the record of each one **Removed**, which then counts toward nobody's caps (ADR 0022). The
/// caller, who erases the Member, holds the locks on them and, by [`lock_posts_of`], on the
/// **Posts**.
///
/// Done here, as for every other reference to a Member; the references' ON DELETE SET NULL is for
/// an older release after a rollback, which knows neither table.
pub async fn forget_who_commented(
    transaction: &mut PgConnection,
    member_id: MemberId,
) -> Result<(), sqlx::Error> {
    let id = member_id.as_uuid();
    // By ascending number, as in `hide_comments_of`.
    sqlx::query!(
        "SELECT FROM comments WHERE posted_by = $1 ORDER BY number FOR UPDATE",
        id,
    )
    .execute(&mut *transaction)
    .await?;
    sqlx::query!(
        "UPDATE comments SET posted_by = NULL WHERE posted_by = $1",
        id
    )
    .execute(&mut *transaction)
    .await?;
    sqlx::query!(
        "UPDATE removed_comments SET posted_by = NULL WHERE posted_by = $1",
        id
    )
    .execute(transaction)
    .await?;
    Ok(())
}

/// Deletes every **Vote** the **Member** `member_id` cast on a **Comment**, **Hidden** ones
/// included, and answers how many. Those of others on the **Comments** of the Member stay.
///
/// It goes before the caller deletes their **Votes** on the **Posts**: the removal of a **Post**
/// takes those on the **Comments** under it first, so the two at once wait for each other and never
/// deadlock.
pub async fn delete_votes_cast_by(
    transaction: &mut PgConnection,
    member_id: MemberId,
) -> Result<u64, sqlx::Error> {
    lock_votes(transaction, &[], Some(member_id)).await?;
    let deleted = sqlx::query!(
        "DELETE FROM comment_votes WHERE member_id = $1",
        member_id.as_uuid(),
    )
    .execute(transaction)
    .await?;
    Ok(deleted.rows_affected())
}
