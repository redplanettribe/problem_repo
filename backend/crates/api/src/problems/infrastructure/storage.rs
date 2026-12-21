//! What the feature's Postgres adapters share.

use domain::members::application::RepositoryError;
use sqlx::PgConnection;
use uuid::Uuid;

/// Writes the searched words of the post `post_id`, a **Problem** or a **Solution**, from the
/// rows they mirror: the names of its **Categories** in the list's order, then its **Tags**. The
/// `search` column of either kind reads them at one weight (spec #311 "Search", ADR 0023).
///
/// Read from the tables, in the transaction that wrote them, so they hold each Tag's stored
/// display form, not the spelling typed. No trigger writes them: spec #311 keeps out a write
/// the code cannot see, as ADR 0010 does. Whatever changes a post's Categories or Tags calls
/// this, or search goes stale without an error.
///
/// One statement for both kinds, so that the words are built in one place. No two posts share an
/// id, so it finds the rows of one kind alone.
pub async fn classify(connection: &mut PgConnection, post_id: Uuid) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "WITH words AS (
             SELECT concat_ws(' ',
                 (SELECT string_agg(name, ' ' ORDER BY position)
                  FROM categories
                  WHERE slug IN (SELECT category_slug FROM problem_categories
                                 WHERE problem_id = $1
                                 UNION ALL
                                 SELECT category_slug FROM solution_categories
                                 WHERE solution_id = $1)),
                 (SELECT string_agg(display, ' ' ORDER BY folded)
                  FROM tags
                  WHERE id IN (SELECT tag_id FROM problem_tags WHERE problem_id = $1
                               UNION ALL
                               SELECT tag_id FROM solution_tags WHERE solution_id = $1))
             ) AS joined
         ), problem AS (
             UPDATE problems SET classification = joined FROM words WHERE id = $1
         )
         UPDATE solutions SET classification = joined FROM words WHERE id = $1",
        post_id,
    )
    .execute(connection)
    .await?;
    Ok(())
}

/// Deletes each **Tag** of `tag_ids` that no post carries now, a **Problem** or a **Solution** and
/// a **Hidden** one counted: a Tag can hold a name, so it does not outlive its last post
/// (spec #311, ADR 0027). A row of `solution_tags` goes with its Tag, so the database would not
/// refuse to delete one a **Solution** still carries: this must look.
pub async fn delete_unused_tags(
    connection: &mut PgConnection,
    tag_ids: &[Uuid],
) -> Result<u64, sqlx::Error> {
    if tag_ids.is_empty() {
        return Ok(0);
    }
    // Locked first, in order of folded form, by a statement of its own: a post or an edit
    // putting one of them on another post holds its row until it commits, so this waits,
    // and the delete's own later snapshot then sees that post's link.
    sqlx::query!(
        "SELECT id FROM tags WHERE id = ANY($1) ORDER BY folded FOR UPDATE",
        tag_ids,
    )
    .fetch_all(&mut *connection)
    .await?;
    let deleted = sqlx::query!(
        "DELETE FROM tags
         WHERE id = ANY($1)
           AND NOT EXISTS (SELECT 1 FROM problem_tags WHERE tag_id = tags.id)
           AND NOT EXISTS (SELECT 1 FROM solution_tags WHERE tag_id = tags.id)",
        tag_ids,
    )
    .execute(connection)
    .await?
    .rows_affected();
    Ok(deleted)
}

/// Logs why storage failed, since the use case is told only that it did.
pub fn failed(action: &'static str) -> impl FnOnce(sqlx::Error) -> RepositoryError {
    move |error| {
        tracing::error!(%error, "cannot {action}");
        RepositoryError
    }
}
