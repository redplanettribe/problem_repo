//! What casting and withdrawing a **Vote** on a **Solution** leave in the logs: what one on a
//! **Problem** leaves and nothing more, through the router and the same subscriber the `backend`
//! binary installs, writing to a buffer.
//!
//! A binary of its own with one test, for the reason `common/logging.rs` gives.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use serde_json::Value;
use sqlx::PgPool;

use common::{
    LoggedIn, NewProblem, NewSolution, block, capture_logs, logged_in_member, vote_as,
    vote_on_solution_as, with_problem, with_solution, withdraw_vote_as,
    withdraw_vote_on_solution_as,
};

/// The path to every value `line` holds, in order.
fn paths(line: &Value, at: &str, found: &mut Vec<String>) {
    match line {
        Value::Object(fields) => {
            for (name, value) in fields {
                paths(value, &format!("{at}/{name}"), found);
            }
        }
        Value::Array(values) => {
            for value in values {
                paths(value, &format!("{at}/*"), found);
            }
        }
        _ => found.push(at.to_owned()),
    }
}

/// The feature's own lines and the requests' in `logged`, each as its message and the names of
/// what it holds: what the driver logs of a statement differs with the statement.
fn shape(logged: &str) -> Vec<(String, Vec<String>)> {
    logged
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).unwrap())
        .filter(|line| !line["target"].as_str().unwrap().starts_with("sqlx"))
        .map(|line| {
            let mut found = Vec::new();
            paths(&line, "", &mut found);
            found.sort();
            (line["fields"]["message"].to_string(), found)
        })
        .collect()
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_vote_on_a_solution_logs_what_one_on_a_problem_does_and_names_the_member_only_when_blocked(
    pool: PgPool,
) {
    let ana = logged_in_member(&pool, "Ana").await;
    with_problem(&pool, &ana, NewProblem::titled("Calles sucias")).await;
    with_solution(&pool, &ana, NewSolution::named("Mapa de la basura"), 1).await;
    let jose = logged_in_member(&pool, "José").await;
    let blocked: LoggedIn = logged_in_member(&pool, "Berta").await;
    block(&pool, &blocked, "spam").await;
    let jose_id = jose.member.id().as_uuid().to_string();
    let blocked_id = blocked.member.id().as_uuid().to_string();
    // At `debug`, below production's `info`, so nothing a Vote logs at any level names him.
    let (guard, buffer) = capture_logs("debug");

    vote_as(&pool, &jose, 1, "").await;
    withdraw_vote_as(&pool, &jose, 1, "").await;
    vote_as(&pool, &blocked, 1, "").await;
    let on_a_problem = buffer.text();
    vote_on_solution_as(&pool, &jose, 1, "").await;
    withdraw_vote_on_solution_as(&pool, &jose, 1, "").await;
    vote_on_solution_as(&pool, &blocked, 1, "").await;
    drop(guard);

    let logged = buffer.text();
    let on_a_solution = &logged[on_a_problem.len()..];
    assert_eq!(shape(on_a_solution), shape(&on_a_problem));
    assert_eq!(
        on_a_solution.matches("request finished").count(),
        3,
        "every request is logged: {on_a_solution}"
    );
    for told in [jose_id.as_str(), "José", "Mapa"] {
        assert!(!on_a_solution.contains(told), "{told}: {on_a_solution}");
    }
    let naming_the_blocked: Vec<_> = on_a_solution
        .lines()
        .filter(|line| line.contains(&blocked_id))
        .collect();
    assert_eq!(naming_the_blocked.len(), 1, "{on_a_solution}");
    assert!(naming_the_blocked[0].contains("a Blocked Member's Vote was refused"));
}
