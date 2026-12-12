use domain::members::MemberId;
use sqlx::PgPool;

use super::read_models::{ProblemReadModel, ProblemSitemapEntryReadModel};

/// Runs a sqlx macro over the Problems a read shows: the one place that decides which those
/// are, so every read of a Problem agrees on it. Anyone sees every Problem not **Hidden**; the
/// **Member** a **Hidden** one is **posted by** sees it too, and nobody else does, so once they
/// leave the site and `posted_by` is cleared nobody sees it at all. The edit spec leaves out
/// **Removed** ones here too.
///
/// Written `visible_problems!(query_as!(...))`, it is what anyone sees. Written
/// `visible_problems!(to reader, query_as!(...))`, with `reader` the `Option<Uuid>` of the
/// Member asking, it is what that reader sees, and `reader` is bound to `$1`, so the query's own
/// arguments start at `$2`.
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
    // `posted_by = NULL` is never true, so a Hidden Problem posted by nobody, or a reader who is
    // nobody, matches no row.
    (to $reader:expr, query_as!($out:path, $select:literal, $rest:literal $(, $arg:expr)* $(,)?)) => {
        sqlx::query_as!(
            $out,
            $select + " FROM problems WHERE (hidden_at IS NULL OR posted_by = $1) " + $rest,
            $reader
            $(, $arg)*
        )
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
            hidden_at IS NOT NULL AS "hidden!", created_at, updated_at"#,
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

/// The Problem with the public `number` as `reader` sees it, or `None` when they see no Problem
/// with it. `reader` is the Member asking, or `None` for someone logged out or a write that
/// must only reach what anyone sees.
pub async fn by_number(
    pool: &PgPool,
    number: i64,
    reader: Option<MemberId>,
) -> Result<Option<ProblemReadModel>, sqlx::Error> {
    let reader = reader.map(|member| member.as_uuid());
    visible_problems!(to reader, query_as!(
        ProblemReadModel,
        r#"SELECT id, number, title, description, place,
            (SELECT username FROM members WHERE members.id = posted_by) AS "posted_by?",
            hidden_at IS NOT NULL AS "hidden!", created_at, updated_at"#,
        "AND number = $2",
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
