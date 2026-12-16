//! The records **Removed** posts leave in `removed_posts` (ADR 0022), written the same way for
//! both kinds: the Solutions feature takes these from the feature's surface.

use domain::members::MemberId;
use domain::problems::{Hiding, ListedRemoval, PostKind, RemovalRecord};
use domain::reports::ReportReason;
use sqlx::{PgConnection, PgPool};
use time::OffsetDateTime;

/// Whether the record of the post of `kind` numbered `number` still names `member_id` as its
/// poster: they removed it themselves, or a maintainer did, while a cap may still count it.
pub async fn removed_by(
    connection: &mut PgConnection,
    kind: PostKind,
    number: i64,
    member_id: MemberId,
) -> Result<bool, sqlx::Error> {
    let recorded = sqlx::query_scalar!(
        r#"SELECT 1 AS "recorded!" FROM removed_posts
           WHERE kind = $1 AND number = $2 AND posted_by = $3"#,
        kind.name(),
        number,
        member_id.as_uuid(),
    )
    .fetch_optional(connection)
    .await?;
    Ok(recorded.is_some())
}

/// Whether a record says the post of `kind` numbered `number` was **Removed**, whoever removed
/// it, so a maintainer's command can tell a number already removed from one never assigned, and a
/// removal applied again after a restore skips one already recorded.
pub async fn removed<'e>(
    executor: impl sqlx::PgExecutor<'e>,
    kind: PostKind,
    number: i64,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM removed_posts WHERE kind = $1 AND number = $2)
               AS "removed!""#,
        kind.name(),
        number,
    )
    .fetch_one(executor)
    .await
}

/// The removal of every **Removed** post of `kind` at or after `since`, from the earliest to the
/// latest, as the kind's list of removals carries it. The records are never deleted, so it
/// reaches as far back as `since` asks.
pub async fn removals_since(
    pool: &PgPool,
    kind: PostKind,
    since: OffsetDateTime,
) -> Result<Vec<ListedRemoval>, sqlx::Error> {
    let removals = sqlx::query!(
        "SELECT number, removed_at, removed_reason FROM removed_posts
         WHERE kind = $1 AND removed_at >= $2
         ORDER BY removed_at, number",
        kind.name(),
        since,
    )
    .fetch_all(pool)
    .await?;
    removals
        .into_iter()
        .map(|removal| {
            let reason = removal
                .removed_reason
                .map(|reason| {
                    // The schema holds only the four reasons a hide takes.
                    ReportReason::from_name(&reason).ok_or_else(|| {
                        sqlx::Error::Decode("a removal has no reason the site knows".into())
                    })
                })
                .transpose()?;
            Ok(ListedRemoval {
                number: removal.number,
                removed_at: removal.removed_at,
                reason,
            })
        })
        .collect()
}

/// Stores `record`, which names the post's poster while a cap may count it, so it waits for
/// whatever locks their row `FOR UPDATE`.
pub async fn store_removal(
    connection: &mut PgConnection,
    record: &RemovalRecord,
) -> Result<(), sqlx::Error> {
    let hide = record.hide();
    sqlx::query!(
        "INSERT INTO removed_posts
             (kind, number, posted_at, removed_at, posted_by, removed_reason, hidden_at,
              hidden_reason)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
        record.kind().name(),
        record.number(),
        record.posted_at(),
        record.removed_at(),
        record.posted_by().map(|poster| poster.as_uuid()),
        record.removed_reason().map(ReportReason::name),
        hide.map(|hide| hide.hidden_at),
        hide.map(|hide| hide.reason.name()),
    )
    .execute(connection)
    .await?;
    Ok(())
}

/// Clears the poster on the record of every **Removed** post of `kind` posted before
/// `posted_before`.
pub async fn forget_posters_before(
    pool: &PgPool,
    kind: PostKind,
    posted_before: OffsetDateTime,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "UPDATE removed_posts SET posted_by = NULL
         WHERE kind = $1 AND posted_by IS NOT NULL AND posted_at < $2",
        kind.name(),
        posted_before,
    )
    .execute(pool)
    .await?;
    Ok(())
}

/// What was recorded when a post was hidden, from its columns, or `None` when it is not
/// **Hidden**.
pub fn stored_hiding(
    hidden_at: Option<OffsetDateTime>,
    reason: Option<String>,
    note: Option<String>,
) -> Result<Option<Hiding>, sqlx::Error> {
    let Some(hidden_at) = hidden_at else {
        return Ok(None);
    };
    // The schema holds a reason on every Hidden post, and only one of the four.
    let reason = reason
        .as_deref()
        .and_then(ReportReason::from_name)
        .ok_or_else(|| sqlx::Error::Decode("a Hidden post has no reason the site knows".into()))?;
    Ok(Some(Hiding::from_storage(reason, note, hidden_at)))
}
