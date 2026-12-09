use sqlx::PgPool;

use super::read_models::ProblemReadModel;

/// At most `limit` Problems after skipping `offset`, newest first; the id breaks ties between
/// equal timestamps.
pub async fn list(
    pool: &PgPool,
    limit: i64,
    offset: i64,
) -> Result<Vec<ProblemReadModel>, sqlx::Error> {
    sqlx::query_as!(
        ProblemReadModel,
        "SELECT id, title, description, created_at, updated_at
         FROM problems
         ORDER BY created_at DESC, id DESC
         LIMIT $1 OFFSET $2",
        limit,
        offset,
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
