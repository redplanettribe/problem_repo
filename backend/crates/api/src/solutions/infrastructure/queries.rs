use domain::members::MemberId;
use domain::solutions::RepositoryAddress;
use sqlx::PgPool;
use time::OffsetDateTime;
use uuid::Uuid;

use super::read_models::{CheckedRepositoryReadModel, SolutionReadModel};

/// Runs a sqlx macro over the **Solutions** a read shows: the one place that decides which those
/// are, as `visible_problems!` does for **Problems**, and by the same rule. Anyone sees every
/// Solution not **Hidden**; written `visible_solutions!(to reader, ...)`, with `reader` the
/// `Option<Uuid>` of the **Member** asking bound to `$1`, it is what that reader sees, a
/// **Hidden** one they posted too.
///
/// It splices `FROM solutions WHERE <visible>` between the query's two literals. A macro,
/// because sqlx checks a query at compile time only when it is written as literals.
macro_rules! visible_solutions {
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
            hidden_at IS NOT NULL AS "hidden!", created_at, updated_at, edited_at"#,
        "AND number = $2",
        number,
    ))
    .fetch_optional(pool)
    .await
}

/// Every Solution anyone can see that addresses the **Problem** `problem_id`, the one it was
/// said of first leading. A **Hidden** one is left out for its poster too.
pub async fn of_problem(
    pool: &PgPool,
    problem_id: Uuid,
) -> Result<Vec<SolutionReadModel>, sqlx::Error> {
    visible_solutions!(query_as!(
        SolutionReadModel,
        r#"SELECT id, number, name, description, host, path, licence, where_to_use,
            (SELECT username FROM members WHERE members.id = posted_by) AS "posted_by?",
            false AS "posted_by_me!", false AS "hidden!", created_at, updated_at, edited_at"#,
        "AND EXISTS (SELECT 1 FROM solution_addresses_problem
                WHERE solution_id = solutions.id AND problem_id = $1)
         ORDER BY (SELECT said_at FROM solution_addresses_problem
                WHERE solution_id = solutions.id AND problem_id = $1), number",
        problem_id,
    ))
    .fetch_all(pool)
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
