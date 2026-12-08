use sqlx::PgPool;

use super::models::Problem;
use crate::http::pagination::PageRequest;

/// One page of Problems, newest first; the id breaks ties between equal timestamps.
pub async fn list(pool: &PgPool, page: PageRequest) -> Result<Vec<Problem>, sqlx::Error> {
    sqlx::query_as!(
        Problem,
        "SELECT id, title, description, created_at, updated_at
         FROM problems
         ORDER BY created_at DESC, id DESC
         LIMIT $1 OFFSET $2",
        page.limit(),
        page.offset(),
    )
    .fetch_all(pool)
    .await
}

/// The number of Problems across every page.
pub async fn count(pool: &PgPool) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar!(r#"SELECT count(*) AS "count!" FROM problems"#)
        .fetch_one(pool)
        .await
}
