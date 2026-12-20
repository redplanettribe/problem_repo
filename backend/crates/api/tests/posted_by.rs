//! What the reads of a **Problem** say about who posted it, on a freshly migrated Postgres per
//! test: **Posted by** with the **Username** as typed and folded, in the list and in the read of
//! one **Problem**, and whether the **Member** asking posted it (spec #249 "The API").

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use axum::http::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;

use common::{
    LoggedIn, NewProblem, logged_in_member, read, read_as, with_problem, with_problem_by_nobody,
};

/// Stores the next **Problem**, posted by `poster`, or by nobody when `None`.
async fn posted_by(pool: &PgPool, poster: Option<&LoggedIn>) {
    let problem = NewProblem::titled("Sin luz");
    match poster {
        Some(poster) => with_problem(pool, poster, problem).await,
        None => with_problem_by_nobody(pool, problem).await,
    };
}

/// What `reader` (nobody when `None`) reads of the **Problem** numbered `number`.
async fn the_problem(pool: &PgPool, number: i64, reader: Option<&LoggedIn>) -> Value {
    let uri = format!("/api/v1/problems/{number}");
    let response = read_as(pool, &uri, reader).await;
    assert_eq!(response.status, StatusCode::OK);
    response.body
}

/// **Posted by** of every listed **Problem**, by number.
async fn listed_posted_by(pool: &PgPool) -> Vec<(Value, Value)> {
    let response = read(pool, "/api/v1/problems", None).await;
    response.body["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| (item["number"].clone(), item["postedBy"].clone()))
        .collect()
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn posted_by_carries_the_username_as_typed_and_folded_in_the_list(pool: PgPool) {
    let jose = logged_in_member(&pool, "José_Peña").await;
    posted_by(&pool, Some(&jose)).await;
    posted_by(&pool, None).await;

    assert_eq!(
        listed_posted_by(&pool).await,
        [
            (json!(2), Value::Null),
            (
                json!(1),
                json!({ "username": "José_Peña", "usernameFolded": "jose_pena" })
            ),
        ]
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn posted_by_carries_the_username_as_typed_and_folded_in_the_read_of_one(pool: PgPool) {
    let jose = logged_in_member(&pool, "José_Peña").await;
    posted_by(&pool, Some(&jose)).await;
    posted_by(&pool, None).await;

    assert_eq!(
        the_problem(&pool, 1, None).await["postedBy"],
        json!({ "username": "José_Peña", "usernameFolded": "jose_pena" })
    );
    assert_eq!(the_problem(&pool, 2, None).await["postedBy"], Value::Null);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn only_the_poster_reads_a_problem_as_posted_by_them(pool: PgPool) {
    let ana = logged_in_member(&pool, "Ana").await;
    let jose = logged_in_member(&pool, "José").await;
    posted_by(&pool, Some(&ana)).await;

    assert_eq!(the_problem(&pool, 1, Some(&ana)).await["postedByMe"], true);
    assert_eq!(
        the_problem(&pool, 1, Some(&jose)).await["postedByMe"],
        false
    );
    assert_eq!(the_problem(&pool, 1, None).await["postedByMe"], false);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_problem_posted_by_nobody_is_posted_by_none_of_its_readers(pool: PgPool) {
    let ana = logged_in_member(&pool, "Ana").await;
    posted_by(&pool, None).await;

    assert_eq!(the_problem(&pool, 1, Some(&ana)).await["postedByMe"], false);
    assert_eq!(the_problem(&pool, 1, None).await["postedByMe"], false);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_poster_of_a_hidden_problem_reads_it_as_theirs(pool: PgPool) {
    let ana = logged_in_member(&pool, "Ana").await;
    posted_by(&pool, Some(&ana)).await;
    sqlx::query("UPDATE problems SET hidden_at = now(), hidden_reason = 'spam' WHERE number = 1")
        .execute(&pool)
        .await
        .unwrap();

    let problem = the_problem(&pool, 1, Some(&ana)).await;

    assert_eq!(problem["hidden"], true);
    assert_eq!(problem["postedByMe"], true);
}
