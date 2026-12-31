//! What removing a **Blocked** **Member's** **Votes** leaves in the logs, through the function
//! the `backend` binary calls and the same subscriber it installs, writing to a buffer.
//!
//! A binary of its own with one test, for the reason `common/logging.rs` gives.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use api::remove_votes_by_username;
use domain::problems::application::RemovedVotes;
use serde_json::{Map, Value};
use sqlx::PgPool;
use time::Duration;

use common::{
    Buffer, NewProblem, NewSolution, PROBLEM, block, capture_logs, logged_in_member,
    vote_on_solution_as, with_comments_ago, with_problems, with_solution, with_vote,
    with_votes_on_comments,
};

/// The one line `buffer` holds whose message is `message`.
fn line_saying(buffer: &Buffer, message: &str) -> Map<String, Value> {
    let mut saying = buffer.lines_saying(message).into_iter();
    let line = saying
        .next()
        .unwrap_or_else(|| panic!("no line says {message:?}"));
    assert!(saying.next().is_none(), "two lines say {message:?}");
    line
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn removing_votes_logs_the_members_id_and_how_many_and_never_the_username(pool: PgPool) {
    let ana = logged_in_member(&pool, "Ana").await;
    let numbers = with_problems(&pool, &ana, 2, &NewProblem::titled("Problema")).await;
    let jose = logged_in_member(&pool, "José").await;
    let jose_id = jose.member.id().as_uuid();
    for number in numbers {
        with_vote(&pool, &jose, number).await;
    }
    let solution = NewSolution::named("Mapa").described("Muestra.");
    let solution = with_solution(&pool, &ana, solution, 1).await;
    vote_on_solution_as(&pool, &jose, solution, "").await;
    let comments = with_comments_ago(&pool, &ana, PROBLEM, 3, Duration::ZERO).await;
    with_votes_on_comments(&pool, &[&jose], &comments).await;
    block(&pool, &jose, "spam").await;
    let (guard, buffer) = capture_logs("debug");

    let first = remove_votes_by_username(&pool, &common::block_list_key(), "jose").await;
    let again = remove_votes_by_username(&pool, &common::block_list_key(), "jose").await;
    drop(guard);

    let removed_on_each = |on_problems, on_solutions, on_comments| {
        Ok(RemovedVotes {
            on_problems,
            on_solutions,
            on_comments,
        })
    };
    assert_eq!(
        (first, again),
        (removed_on_each(2, 1, 3), removed_on_each(0, 0, 0))
    );
    let log = buffer.text();
    let removed = line_saying(&buffer, "the Member's Votes are removed");
    assert_eq!(removed["member_id"], jose_id.to_string(), "{log}");
    assert_eq!(removed["votes_removed"], 2, "{log}");
    assert_eq!(removed["solution_votes_removed"], 1, "{log}");
    assert_eq!(removed["comment_votes_removed"], 3, "{log}");
    let none = line_saying(&buffer, "the Member held no Votes; nothing changed");
    assert_eq!(none["member_id"], jose_id.to_string(), "{log}");
    assert_eq!(none["votes_removed"], 0, "{log}");
    assert_eq!(none["solution_votes_removed"], 0, "{log}");
    assert_eq!(none["comment_votes_removed"], 0, "{log}");
    assert!(!log.to_lowercase().contains("jos"), "{log}");
}
