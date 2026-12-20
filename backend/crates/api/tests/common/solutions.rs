//! **Solutions** and the statements that one addresses a **Problem**.

use sqlx::PgPool;
use time::OffsetDateTime;

use super::LoggedIn;

/// Stores that `member` said at `said_at` that the **Solution** numbered `solution` addresses the
/// **Problem** numbered `problem`, and logs nothing.
pub async fn said(
    pool: &PgPool,
    member: &LoggedIn,
    solution: i64,
    problem: i64,
    said_at: OffsetDateTime,
) {
    sqlx::query(
        "INSERT INTO solution_addresses_problem (solution_id, problem_id, said_by, said_at)
         SELECT solutions.id, problems.id, $1, $4
         FROM solutions, problems WHERE solutions.number = $2 AND problems.number = $3",
    )
    .bind(member.member.id().as_uuid())
    .bind(solution)
    .bind(problem)
    .bind(said_at)
    .execute(pool)
    .await
    .unwrap();
}
