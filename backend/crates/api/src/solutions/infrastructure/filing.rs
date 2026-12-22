//! How a **Solution** is filed: its own links to **Categories** and **Tags**, which no
//! **Problem's** touch (ADR 0027). The rows of the Tags are the one pool's, in `problems`.

use domain::problems::{CategoryChoice, Tag};
use domain::solutions::application::SolutionContent;
use sqlx::PgConnection;
use uuid::Uuid;

use crate::problems::classify;

/// Files the **Solution** `solution_id`, which is filed under nothing, under `categories`, puts
/// the **Tags** `tag_ids` on it, and writes the searched words both add to it.
pub async fn file(
    connection: &mut PgConnection,
    solution_id: Uuid,
    categories: &CategoryChoice,
    tag_ids: &[Uuid],
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "INSERT INTO solution_categories (solution_id, category_slug)
         SELECT $1, unnest($2::text[])",
        solution_id,
        categories.slugs(),
    )
    .execute(&mut *connection)
    .await?;
    sqlx::query!(
        "INSERT INTO solution_tags (solution_id, tag_id) SELECT $1, unnest($2::uuid[])",
        solution_id,
        tag_ids,
    )
    .execute(&mut *connection)
    .await?;
    classify(connection, solution_id).await
}

/// The ids of the **Tags** the **Solution** `solution_id` carries.
pub async fn tags_on(
    connection: &mut PgConnection,
    solution_id: Uuid,
) -> Result<Vec<Uuid>, sqlx::Error> {
    sqlx::query_scalar!(
        "SELECT tag_id FROM solution_tags WHERE solution_id = $1",
        solution_id
    )
    .fetch_all(connection)
    .await
}

/// Locks the **Tags** the **Solution** `solution_id` carries, in order of folded form, and answers
/// their ids. For a write that takes them off without [`claim_tags`](crate::problems::claim_tags),
/// before it does: a maintainer's refusal or merge locks a Tag and then deletes its links, so
/// deleting the links first would deadlock with it.
pub async fn lock_tags_on(
    connection: &mut PgConnection,
    solution_id: Uuid,
) -> Result<Vec<Uuid>, sqlx::Error> {
    sqlx::query_scalar!(
        "SELECT id FROM tags JOIN solution_tags ON tag_id = id
         WHERE solution_id = $1
         ORDER BY folded FOR UPDATE OF tags",
        solution_id
    )
    .fetch_all(connection)
    .await
}

/// Takes the **Solution** `solution_id` out of every **Category** and every **Tag** off it. The
/// caller then deletes the Tags no post carries any more.
pub async fn unfile(connection: &mut PgConnection, solution_id: Uuid) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "DELETE FROM solution_categories WHERE solution_id = $1",
        solution_id
    )
    .execute(&mut *connection)
    .await?;
    sqlx::query!(
        "DELETE FROM solution_tags WHERE solution_id = $1",
        solution_id
    )
    .execute(connection)
    .await?;
    Ok(())
}

/// Whether the **Solution** `solution_id` is filed under exactly the **Categories** of `content`
/// and carries exactly its **Tags**, each compared as a set, a Tag by its folded form.
pub async fn is_filed_as(
    connection: &mut PgConnection,
    solution_id: Uuid,
    content: &SolutionContent,
) -> Result<bool, sqlx::Error> {
    let folded: Vec<&str> = content.tags.as_slice().iter().map(Tag::folded).collect();
    sqlx::query_scalar!(
        r#"SELECT
               ARRAY(SELECT category_slug FROM solution_categories
                     WHERE solution_id = $1 ORDER BY category_slug)
                   = ARRAY(SELECT unnest($2::text[]) ORDER BY 1)
               AND ARRAY(SELECT folded FROM solution_tags JOIN tags ON id = tag_id
                         WHERE solution_id = $1 ORDER BY folded)
                   = ARRAY(SELECT unnest($3::text[]) ORDER BY 1)
               AS "same!""#,
        solution_id,
        content.categories.slugs(),
        &folded as &[&str],
    )
    .fetch_one(connection)
    .await
}
