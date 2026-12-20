//! **Solutions** and the statements that one addresses a **Problem**: posting, editing and
//! removing one as a **Member**, and saying or withdrawing that it addresses a Problem.

use sqlx::PgPool;
use time::OffsetDateTime;

use super::{LoggedIn, OnTheSite, TestResponse, press};

/// `member` gives a **Repository** on the page of the **Problem** numbered `problem`, the first
/// step of posting a **Solution**, with `body` as the form writes it (`repository=...`, and the
/// rest of the form when the browser kept it).
pub async fn check_repository_as(
    on: &impl OnTheSite,
    member: &LoggedIn,
    problem: i64,
    body: &str,
) -> TestResponse {
    let uri = format!("/api/v1/problems/{problem}/solutions/check");
    press(on, &uri, body, Some(&member.cookie)).await
}

/// `member` posts the **Solution** in `body`, the second step's form as the browser writes it,
/// for the **Problem** numbered `problem`.
pub async fn post_solution_as(
    on: &impl OnTheSite,
    member: &LoggedIn,
    problem: i64,
    body: &str,
) -> TestResponse {
    let uri = format!("/api/v1/problems/{problem}/solutions");
    press(on, &uri, body, Some(&member.cookie)).await
}

/// `member` saves the edit form of the **Solution** numbered `number` with `body`, as the
/// browser writes it.
pub async fn edit_solution_as(
    on: &impl OnTheSite,
    member: &LoggedIn,
    number: i64,
    body: &str,
) -> TestResponse {
    let uri = format!("/api/v1/solutions/{number}/edit");
    press(on, &uri, body, Some(&member.cookie)).await
}

/// `member` presses "Sí, eliminar" on the **Solution** numbered `number`.
pub async fn remove_solution_as(
    on: &impl OnTheSite,
    member: &LoggedIn,
    number: i64,
) -> TestResponse {
    let uri = format!("/api/v1/solutions/{number}/remove");
    press(on, &uri, "", Some(&member.cookie)).await
}

/// `member` says through the site that the **Solution** numbered `solution` addresses the
/// **Problem** numbered `problem`.
pub async fn say_addresses_as(
    on: &impl OnTheSite,
    member: &LoggedIn,
    problem: i64,
    solution: i64,
) -> TestResponse {
    let uri = format!("/api/v1/problems/{problem}/solutions/{solution}/address");
    press(on, &uri, "", Some(&member.cookie)).await
}

/// `member` undoes through the site that the **Solution** numbered `solution` addresses the
/// **Problem** numbered `problem`.
pub async fn withdraw_addresses_as(
    on: &impl OnTheSite,
    member: &LoggedIn,
    problem: i64,
    solution: i64,
) -> TestResponse {
    let uri = format!("/api/v1/problems/{problem}/solutions/{solution}/withdraw");
    press(on, &uri, "", Some(&member.cookie)).await
}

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
