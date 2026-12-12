use sqlx::PgPool;

use super::read_models::{ProblemReadModel, ProblemSitemapEntryReadModel};

/// Runs a sqlx macro over the Problems anyone may see: the one place that decides which those
/// are, so every read of a Problem agrees on it. Today that is every Problem not **Hidden**,
/// for everyone: until a read knows who asks, it cannot tell the poster, the one person the
/// glossary lets still see it. The edit spec leaves out **Removed** ones here too.
///
/// It splices `FROM problems WHERE <visible>` between the query's two literals, so the second
/// one opens with `AND` or with what follows a `WHERE`. A macro, not a function or a constant,
/// because sqlx checks a query at compile time only when it is written as literals.
macro_rules! visible_problems {
    (query_as!($out:path, $select:literal, $rest:literal $(, $arg:expr)* $(,)?)) => {
        sqlx::query_as!($out, $select + " FROM problems WHERE hidden_at IS NULL " + $rest $(, $arg)*)
    };
    (query_scalar!($select:literal, $rest:literal $(, $arg:expr)* $(,)?)) => {
        sqlx::query_scalar!($select + " FROM problems WHERE hidden_at IS NULL " + $rest $(, $arg)*)
    };
}

/// At most `limit` visible Problems after skipping `offset`, newest first; the id breaks ties
/// between equal timestamps.
pub async fn list(
    pool: &PgPool,
    limit: i64,
    offset: i64,
) -> Result<Vec<ProblemReadModel>, sqlx::Error> {
    visible_problems!(query_as!(
        ProblemReadModel,
        r#"SELECT id, number, title, description, place,
            (SELECT username FROM members WHERE members.id = posted_by) AS "posted_by?",
            created_at, updated_at"#,
        "ORDER BY created_at DESC, id DESC LIMIT $1 OFFSET $2",
        limit,
        offset,
    ))
    .fetch_all(pool)
    .await
}

/// The number of visible Problems across every page.
pub async fn count(pool: &PgPool) -> Result<i64, sqlx::Error> {
    visible_problems!(query_scalar!(r#"SELECT count(*) AS "count!""#, ""))
        .fetch_one(pool)
        .await
}

/// The visible Problem with the public `number`, or `None` when no visible Problem has it.
pub async fn by_number(
    pool: &PgPool,
    number: i64,
) -> Result<Option<ProblemReadModel>, sqlx::Error> {
    visible_problems!(query_as!(
        ProblemReadModel,
        r#"SELECT id, number, title, description, place,
            (SELECT username FROM members WHERE members.id = posted_by) AS "posted_by?",
            created_at, updated_at"#,
        "AND number = $1",
        number,
    ))
    .fetch_optional(pool)
    .await
}

/// Every visible Problem's address and last change, in order of number, all at once.
pub async fn sitemap(pool: &PgPool) -> Result<Vec<ProblemSitemapEntryReadModel>, sqlx::Error> {
    visible_problems!(query_as!(
        ProblemSitemapEntryReadModel,
        "SELECT number, title, updated_at",
        "ORDER BY number",
    ))
    .fetch_all(pool)
    .await
}
