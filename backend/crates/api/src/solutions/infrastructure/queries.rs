use domain::members::MemberId;
use domain::solutions::RepositoryAddress;
use sqlx::{PgConnection, PgPool};
use time::OffsetDateTime;
use uuid::Uuid;

use super::read_models::{
    CheckedRepositoryReadModel, PostedByMemberCountReadModel, ProposedSolutionReadModel,
    SolutionReadModel, SolutionSitemapEntryReadModel,
};

/// Runs a sqlx macro over the **Solutions** a read shows: the one place that decides which those
/// are, as `visible_problems!` does for **Problems**, and by the same rule. Anyone sees every
/// Solution not **Hidden**; written `visible_solutions!(to reader, ...)`, with `reader` the
/// `Option<Uuid>` of the **Member** asking bound to `$1`, it is what that reader sees, a
/// **Hidden** one they posted too.
///
/// It splices `FROM solutions WHERE <visible>` between the query's two literals. A macro,
/// because sqlx checks a query at compile time only when it is written as literals.
macro_rules! visible_solutions {
    (query_scalar!($select:literal, $rest:literal $(, $arg:expr)* $(,)?)) => {
        sqlx::query_scalar!($select + " FROM solutions WHERE hidden_at IS NULL " + $rest $(, $arg)*)
    };
    (query_as!($out:path, $select:literal, $rest:literal $(, $arg:expr)* $(,)?)) => {
        sqlx::query_as!($out, $select + " FROM solutions WHERE hidden_at IS NULL " + $rest $(, $arg)*)
    };
    (to $reader:expr, query_as!($out:path, $select:literal, $rest:literal $(, $arg:expr)* $(,)?)) => {
        sqlx::query_as!(
            $out,
            $select + " FROM solutions WHERE (hidden_at IS NULL OR posted_by = $1) " + $rest,
            $reader
            $(, $arg)*
        )
    };
}

/// The Solution numbered `number`, if `reader` sees it.
pub async fn by_number(
    pool: &PgPool,
    number: i64,
    reader: Option<MemberId>,
) -> Result<Option<SolutionReadModel>, sqlx::Error> {
    let reader = reader.map(|member| member.as_uuid());
    visible_solutions!(to reader, query_as!(
        SolutionReadModel,
        r#"SELECT id, number, name, description, host, path, licence, where_to_use,
            (SELECT username FROM members WHERE members.id = posted_by) AS "posted_by?",
            COALESCE(posted_by = $1, false) AS "posted_by_me!",
            hidden_at IS NOT NULL AS "hidden!", false AS "may_withdraw!", created_at,
            updated_at, edited_at"#,
        "AND number = $2",
        number,
    ))
    .fetch_optional(pool)
    .await
}

/// The address and last change of every Solution anyone can see, in order of number, all at once.
pub async fn sitemap(pool: &PgPool) -> Result<Vec<SolutionSitemapEntryReadModel>, sqlx::Error> {
    visible_solutions!(query_as!(
        SolutionSitemapEntryReadModel,
        "SELECT number, name, updated_at",
        "ORDER BY number",
    ))
    .fetch_all(pool)
    .await
}

/// Every Solution anyone can see that addresses the **Problem** `problem_id`, the one it was
/// said of first leading, each with whether `reader` may withdraw that it does: they said it, and
/// it is not the Solution's only statement, as the withdrawal judges again. A **Hidden** one is
/// left out for its poster too.
pub async fn of_problem(
    pool: &PgPool,
    problem_id: Uuid,
    reader: Option<MemberId>,
) -> Result<Vec<SolutionReadModel>, sqlx::Error> {
    visible_solutions!(query_as!(
        SolutionReadModel,
        r#"SELECT id, number, name, description, host, path, licence, where_to_use,
            (SELECT username FROM members WHERE members.id = posted_by) AS "posted_by?",
            false AS "posted_by_me!", false AS "hidden!",
            EXISTS (SELECT 1 FROM solution_addresses_problem
                WHERE solution_id = solutions.id AND problem_id = $1 AND said_by = $2)
            AND (SELECT count(*) FROM solution_addresses_problem
                WHERE solution_id = solutions.id) > 1 AS "may_withdraw!",
            created_at, updated_at, edited_at"#,
        "AND EXISTS (SELECT 1 FROM solution_addresses_problem
                WHERE solution_id = solutions.id AND problem_id = $1)
         ORDER BY (SELECT said_at FROM solution_addresses_problem
                WHERE solution_id = solutions.id AND problem_id = $1), number",
        problem_id,
        reader.map(|member| member.as_uuid()),
    ))
    .fetch_all(pool)
    .await
}

/// How many Solutions [`of_problem`] answers for the **Problem** `problem_id`.
pub async fn count_of_problem(pool: &PgPool, problem_id: Uuid) -> Result<i64, sqlx::Error> {
    visible_solutions!(query_scalar!(
        r#"SELECT count(*) AS "count!""#,
        "AND EXISTS (SELECT 1 FROM solution_addresses_problem
                WHERE solution_id = solutions.id AND problem_id = $1)",
        problem_id,
    ))
    .fetch_one(pool)
    .await
}

/// At most `limit` of the Solutions `member` posted that `reader` sees, after skipping `offset`,
/// newest first: the second list of their **Public page**. `member`'s own **Hidden** ones are
/// among them only when `reader` is `member`. One they only said addresses a **Problem** is not.
pub async fn posted_by_member(
    pool: &PgPool,
    member: MemberId,
    limit: i64,
    offset: i64,
    reader: Option<MemberId>,
) -> Result<Vec<SolutionReadModel>, sqlx::Error> {
    let reader = reader.map(|member| member.as_uuid());
    visible_solutions!(to reader, query_as!(
        SolutionReadModel,
        r#"SELECT id, number, name, description, host, path, licence, where_to_use,
            (SELECT username FROM members WHERE members.id = posted_by) AS "posted_by?",
            COALESCE(posted_by = $1, false) AS "posted_by_me!",
            hidden_at IS NOT NULL AS "hidden!", false AS "may_withdraw!", created_at,
            updated_at, edited_at"#,
        "AND posted_by = $2 ORDER BY created_at DESC, id DESC LIMIT $3 OFFSET $4",
        member.as_uuid(),
        limit,
        offset,
    ))
    .fetch_all(pool)
    .await
}

/// How many of the Solutions `member` posted `reader` sees, across every page of
/// [`posted_by_member`], and whether any of those is **Hidden**: only when `reader` is `member`
/// can it be, as nobody else sees a **Hidden** one.
pub async fn count_posted_by_member(
    pool: &PgPool,
    member: MemberId,
    reader: Option<MemberId>,
) -> Result<PostedByMemberCountReadModel, sqlx::Error> {
    let reader = reader.map(|member| member.as_uuid());
    visible_solutions!(to reader, query_as!(
        PostedByMemberCountReadModel,
        r#"SELECT count(*) AS "total!",
            COALESCE(bool_or(hidden_at IS NOT NULL), false) AS "any_hidden!""#,
        "AND posted_by = $2",
        member.as_uuid(),
    ))
    .fetch_one(pool)
    .await
}

/// Locks the Solution numbered `number` while anyone can see it, until `transaction` ends, and
/// answers its id. A hide or a removal under way is waited for, and so is anything else being
/// said of it, so that its statements may be counted.
pub async fn lock_visible_solution(
    transaction: &mut PgConnection,
    number: i64,
) -> Result<Option<Uuid>, sqlx::Error> {
    visible_solutions!(query_scalar!(
        "SELECT id",
        "AND number = $1 FOR NO KEY UPDATE",
        number
    ))
    .fetch_optional(transaction)
    .await
}

/// The Solution the **Repository** of `check` already is, if it is one, beside the **Problem**
/// `problem_id` it is proposed for. It reads `solutions` directly, since a **Hidden** one, which
/// is marked so, may not be proposed either.
pub async fn proposed_solution(
    pool: &PgPool,
    check: &CheckedRepositoryReadModel,
    problem_id: Uuid,
) -> Result<Option<ProposedSolutionReadModel>, sqlx::Error> {
    sqlx::query_as!(
        ProposedSolutionReadModel,
        r#"SELECT number, name, description, hidden_at IS NOT NULL AS "hidden!",
               EXISTS (SELECT 1 FROM solution_addresses_problem
                   WHERE solution_id = solutions.id AND problem_id = $3) AS "addresses_it!"
           FROM solutions
           WHERE host = $1 AND host_repository_id = $2"#,
        check.host,
        check.host_repository_id,
        problem_id,
    )
    .fetch_optional(pool)
    .await
}

/// What its host answered the **Member** `member_id` about the **Repository** at `address`, in
/// the latest of their checks asked for after `after` that found it public, or `None` when no
/// check of theirs did.
///
/// A renamed **Repository** is found by the path it was asked for by and by the one it has now.
/// Paths are compared without regard to capitals, as the hosts compare them.
pub async fn latest_public_check(
    pool: &PgPool,
    member_id: MemberId,
    address: &RepositoryAddress,
    after: OffsetDateTime,
) -> Result<Option<CheckedRepositoryReadModel>, sqlx::Error> {
    sqlx::query_as!(
        CheckedRepositoryReadModel,
        r#"SELECT host, host_repository_id AS "host_repository_id!", path AS "path!", licence,
               checked_at
           FROM repository_checks
           WHERE member_id = $1 AND checked_at > $2 AND host = $3 AND path IS NOT NULL
             AND lower($4) IN (lower(path), lower(asked_path))
           ORDER BY checked_at DESC, id DESC
           LIMIT 1"#,
        member_id.as_uuid(),
        after,
        address.host().domain_name(),
        address.path(),
    )
    .fetch_optional(pool)
    .await
}
