use domain::members::MemberId;
use domain::problems::ListedRemoval;
use domain::reports::ReportReason;
use sqlx::PgPool;
use time::OffsetDateTime;

use super::read_models::{ProblemReadModel, ProblemSitemapEntryReadModel};

/// Runs a sqlx macro over the Problems a read shows: the one place that decides which those
/// are, so every read of a Problem agrees on it. Anyone sees every Problem not **Hidden**; the
/// **Member** a **Hidden** one is **posted by** sees it too, and nobody else does, so once they
/// leave the site and `posted_by` is cleared nobody sees it at all. A **Removed** Problem needs
/// no condition here: its row is deleted, and only a record with no content is left (ADR 0022).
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
    (to $reader:expr, query_scalar!($select:literal, $rest:literal $(, $arg:expr)* $(,)?)) => {
        sqlx::query_scalar!(
            $select + " FROM problems WHERE (hidden_at IS NULL OR posted_by = $1) " + $rest,
            $reader
            $(, $arg)*
        )
    };
}

/// The order of the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListOrder {
    /// Newest first.
    Newest,
    /// Most **Votes** first, equal counts newest first.
    Votes,
}

/// At most `limit` visible Problems after skipping `offset`, in `order`, each with whether
/// `reader` holds a **Vote** on it. Either order ends newest first, and the id breaks ties
/// between equal timestamps.
pub async fn list(
    pool: &PgPool,
    order: ListOrder,
    limit: i64,
    offset: i64,
    reader: Option<MemberId>,
) -> Result<Vec<ProblemReadModel>, sqlx::Error> {
    let reader = reader.map(|member| member.as_uuid());
    // One query for both orders, since sqlx checks only literals: ordered newest first, the
    // first key is null for every row and orders nothing.
    visible_problems!(query_as!(
        ProblemReadModel,
        r#"SELECT id, number, title, description, place,
            (SELECT username FROM members WHERE members.id = posted_by) AS "posted_by?",
            COALESCE(posted_by = $3, false) AS "posted_by_me!",
            hidden_at IS NOT NULL AS "hidden!", created_at, updated_at, edited_at,
            (SELECT count(*) FROM votes WHERE problem_id = problems.id) AS "votes!",
            EXISTS (SELECT 1 FROM votes WHERE problem_id = problems.id AND member_id = $3)
                AS "voted_by_me!""#,
        "ORDER BY CASE WHEN $4 THEN (SELECT count(*) FROM votes WHERE problem_id = problems.id)
            END DESC NULLS LAST, created_at DESC, id DESC
         LIMIT $1 OFFSET $2",
        limit,
        offset,
        reader,
        order == ListOrder::Votes,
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

/// The Problem with the public `number` as `reader` sees it, with whether they hold a **Vote**
/// on it, or `None` when they see no Problem with it. `reader` is the Member asking, or `None`
/// for someone logged out or a write that must only reach what anyone sees.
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
            COALESCE(posted_by = $1, false) AS "posted_by_me!",
            hidden_at IS NOT NULL AS "hidden!", created_at, updated_at, edited_at,
            (SELECT count(*) FROM votes WHERE problem_id = problems.id) AS "votes!",
            EXISTS (SELECT 1 FROM votes WHERE problem_id = problems.id AND member_id = $1)
                AS "voted_by_me!""#,
        "AND number = $2",
        number,
    ))
    .fetch_optional(pool)
    .await
}

/// At most `limit` of the Problems `member` posted that `reader` sees, after skipping
/// `offset`, newest first, each with whether `reader` holds a **Vote** on it: the list of their
/// **Public page**. `member`'s own **Hidden** ones are among them only when `reader` is
/// `member`.
pub async fn posted_by_member(
    pool: &PgPool,
    member: MemberId,
    limit: i64,
    offset: i64,
    reader: Option<MemberId>,
) -> Result<Vec<ProblemReadModel>, sqlx::Error> {
    let reader = reader.map(|member| member.as_uuid());
    visible_problems!(to reader, query_as!(
        ProblemReadModel,
        r#"SELECT id, number, title, description, place,
            (SELECT username FROM members WHERE members.id = posted_by) AS "posted_by?",
            COALESCE(posted_by = $1, false) AS "posted_by_me!",
            hidden_at IS NOT NULL AS "hidden!", created_at, updated_at, edited_at,
            (SELECT count(*) FROM votes WHERE problem_id = problems.id) AS "votes!",
            EXISTS (SELECT 1 FROM votes WHERE problem_id = problems.id AND member_id = $1)
                AS "voted_by_me!""#,
        "AND posted_by = $2 ORDER BY created_at DESC, id DESC LIMIT $3 OFFSET $4",
        member.as_uuid(),
        limit,
        offset,
    ))
    .fetch_all(pool)
    .await
}

/// How many of the Problems `member` posted `reader` sees, across every page of
/// [`posted_by_member`], and whether any of those is **Hidden**: only when `reader` is `member`
/// can it be, as nobody else sees a **Hidden** one.
pub async fn count_posted_by_member(
    pool: &PgPool,
    member: MemberId,
    reader: Option<MemberId>,
) -> Result<PostedByMemberCount, sqlx::Error> {
    let reader = reader.map(|member| member.as_uuid());
    visible_problems!(to reader, query_as!(
        PostedByMemberCount,
        r#"SELECT count(*) AS "total!",
            COALESCE(bool_or(hidden_at IS NOT NULL), false) AS "any_hidden!""#,
        "AND posted_by = $2",
        member.as_uuid(),
    ))
    .fetch_one(pool)
    .await
}

/// What [`count_posted_by_member`] reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PostedByMemberCount {
    /// How many the reader sees.
    pub total: i64,
    /// Whether any of them is **Hidden**.
    pub any_hidden: bool,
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

/// Whether a record says the **Problem** numbered `number` was **Removed**, whoever removed it,
/// so a maintainer's command can tell a number already removed from one never assigned, and a
/// removal applied again after a restore skips one already recorded.
pub async fn removed<'e>(
    executor: impl sqlx::PgExecutor<'e>,
    number: i64,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM removed_posts WHERE kind = 'problem' AND number = $1)
               AS "removed!""#,
        number,
    )
    .fetch_one(executor)
    .await
}

/// Every **Removed** **Problem's** removal at or after `since`, from the earliest to the
/// latest, as the list of removals carries it. The records are never deleted, so it reaches as
/// far back as `since` asks.
pub async fn removals_since(
    pool: &PgPool,
    since: OffsetDateTime,
) -> Result<Vec<ListedRemoval>, sqlx::Error> {
    let removals = sqlx::query!(
        "SELECT number, removed_at, removed_reason FROM removed_posts
         WHERE kind = 'problem' AND removed_at >= $1
         ORDER BY removed_at, number",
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
