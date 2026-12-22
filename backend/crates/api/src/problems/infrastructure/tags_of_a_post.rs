//! Putting **Tags** on a post of either kind: the rows of the one pool and the log of the Tags
//! created, which the cap on new Tags counts (ADR 0019, ADR 0027). Linking a Tag to a post belongs
//! to the repository of that kind of post.

use domain::members::MemberId;
use domain::problems::{NewTagCap, Tag, TagCapReached, Tags};
use sqlx::PgConnection;
use time::OffsetDateTime;
use uuid::Uuid;

/// Finds or creates the row of each of `tags` for a post the **Member** `member_id` writes `at`,
/// and answers their ids, for the caller to link to the post; or, when the ones it would create
/// pass `cap`, creates none. Each one created that the cap counts is logged.
///
/// `carried` are the ids of the **Tags** the post already carries, none for a new one: they are
/// locked with the rest. The caller holds the Member's row locked, so that two forms of theirs, on
/// posts of either kind, cannot both be let in by the same count.
pub async fn claim_tags(
    connection: &mut PgConnection,
    member_id: MemberId,
    at: OffsetDateTime,
    carried: &[Uuid],
    tags: &Tags,
    cap: &NewTagCap,
) -> Result<Result<Vec<Uuid>, TagCapReached>, sqlx::Error> {
    let new = lock_tags(connection, carried, tags).await?;
    if let Err(reached) = judge_new_tags(connection, member_id, cap, new).await? {
        return Ok(Err(reached));
    }
    let (ids, created) = find_or_create(connection, tags).await?;
    log_tag_creations(connection, member_id, at, created).await?;
    Ok(Ok(ids))
}

/// Locks, in one statement and in order of folded form, every **Tag** of the ids
/// `carried` and every one of `tags` that exists, and answers how many of `tags`
/// have no row and are not reached by following a merge: the ones the post or edit would
/// create that the cap on new Tags counts (see [`Tags::countable`]).
///
/// An edit then takes no other Tag lock out of that order, so two edits swapping Tags between
/// two posts never deadlock. A Tag locked cannot be deleted before this commits, so it is
/// not created again behind the count; one another transaction creates meanwhile is counted
/// as new and then reused, which only errs on the side of the cap.
async fn lock_tags(
    connection: &mut PgConnection,
    carried: &[Uuid],
    tags: &Tags,
) -> Result<usize, sqlx::Error> {
    let folded: Vec<&str> = tags.as_slice().iter().map(Tag::folded).collect();
    let locked = sqlx::query_scalar!(
        "SELECT folded FROM tags
         WHERE id = ANY($1)
            OR folded = ANY($2::text[])
         ORDER BY folded
         FOR UPDATE",
        carried,
        &folded as &[&str],
    )
    .fetch_all(connection)
    .await?;
    Ok(tags
        .countable()
        .filter(|tag| !locked.iter().any(|row| row == tag.folded()))
        .count())
}

/// Whether `new` more **Tags** fit `cap` beside those the **Member** `member_id` created after
/// [`NewTagCap::counted_after`]. Inside a transaction that locks the Member, two forms of
/// theirs cannot both be let in by the same count.
async fn judge_new_tags(
    connection: &mut PgConnection,
    member_id: MemberId,
    cap: &NewTagCap,
    new: usize,
) -> Result<Result<(), TagCapReached>, sqlx::Error> {
    if new == 0 {
        return Ok(Ok(()));
    }
    let created = sqlx::query_scalar!(
        "SELECT created_at FROM tag_creations WHERE member_id = $1 AND created_at > $2",
        member_id.as_uuid(),
        cap.counted_after(),
    )
    .fetch_all(connection)
    .await?;
    Ok(cap.judge(&created, new))
}

/// The ids of `tags`, creating the row of each **Tag** nobody has used yet, and how many of the
/// ones it created count toward the cap on new Tags: a Tag the form
/// reached by following a merge gets its row if it has none, but never counts (see
/// [`Tags::counts`]).
///
/// A Tag that exists keeps its row and display form, whatever spelling was typed. Of two
/// transactions creating the same Tag at once, the second waits on the unique folded form and,
/// once the first commits, reuses its row, so only the first may count it as created; the id
/// is issued here, never by the database.
async fn find_or_create(
    connection: &mut PgConnection,
    tags: &Tags,
) -> Result<(Vec<Uuid>, usize), sqlx::Error> {
    if tags.as_slice().is_empty() {
        return Ok((Vec::new(), 0));
    }
    // Inserted in order of folded form, so two posts creating the same new Tags wait on them
    // in the same order and never deadlock.
    let mut sorted: Vec<_> = tags.as_slice().iter().collect();
    sorted.sort_unstable_by_key(|tag| tag.folded());
    let (ids, (folded, display)): (Vec<Uuid>, (Vec<&str>, Vec<&str>)) = sorted
        .into_iter()
        .map(|tag| (Uuid::now_v7(), (tag.folded(), tag.display())))
        .unzip();
    // The no-op update locks a Tag that exists until this commits, so an edit or a removal
    // taking it off its last other post waits, then sees the caller's link and keeps the row; if
    // that one deleted the row first, this waits for it and creates the Tag again.
    // A row this statement inserted has no `xmax`; one the update locked has this
    // transaction's.
    let rows = sqlx::query!(
        r#"INSERT INTO tags (id, folded, display)
           SELECT * FROM unnest($1::uuid[], $2::text[], $3::text[])
           ON CONFLICT (folded) DO UPDATE SET folded = EXCLUDED.folded
           RETURNING id, folded, xmax = 0 AS "created!""#,
        &ids,
        &folded as &[&str],
        &display as &[&str],
    )
    .fetch_all(connection)
    .await?;
    let created = rows
        .iter()
        .filter(|row| row.created && tags.counts(&row.folded))
        .count();
    let tag_ids: Vec<Uuid> = rows.into_iter().map(|row| row.id).collect();
    Ok((tag_ids, created))
}

/// Logs `count` **Tags** created by the **Member** `member_id` at `created_at`: who and when,
/// never which, since a Tag can hold a name. The ids are issued here, never by the database.
async fn log_tag_creations(
    connection: &mut PgConnection,
    member_id: MemberId,
    created_at: OffsetDateTime,
    count: usize,
) -> Result<(), sqlx::Error> {
    if count == 0 {
        return Ok(());
    }
    let ids: Vec<Uuid> = (0..count).map(|_| Uuid::now_v7()).collect();
    sqlx::query!(
        "INSERT INTO tag_creations (id, member_id, created_at)
         SELECT unnest($1::uuid[]), $2, $3",
        &ids,
        member_id.as_uuid(),
        created_at,
    )
    .execute(connection)
    .await?;
    Ok(())
}
