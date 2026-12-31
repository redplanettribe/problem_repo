//! What the two forms of the pill of a **Comment** leave in the logs (spec #516, story 23), through the
//! router and the same subscriber the `backend` binary installs, writing to a buffer. What the use
//! cases leave is in `comment_vote_logging.rs`.
//!
//! A binary of its own with one test, for the reason `common/logging.rs` gives.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use axum::http::StatusCode;
use sqlx::PgPool;

use common::{
    PROBLEM, ana_and_two_posts, block, capture_logs, logged_in_member, press_vote_on_comment_as,
    press_withdraw_vote_on_comment_as, renumber_comment, with_comment,
};

/// A number no id, time or count of a log line holds by chance.
const NUMBER: i64 = 7_351_946_028;

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_vote_on_a_comment_is_logged_without_the_member_and_a_blocked_ones_refusal_without_it(
    pool: PgPool,
) {
    let ana = ana_and_two_posts(&pool).await;
    let comment = with_comment(&pool, &ana, PROBLEM, "Uno").await;
    renumber_comment(&pool, comment, NUMBER).await;
    let jose = logged_in_member(&pool, "José").await;
    let jose_id = jose.member.id().as_uuid().to_string();
    // At `debug`, below production's `info`, so nothing a Vote logs at any level names him.
    let (guard, buffer) = capture_logs("debug");

    for _ in 0..2 {
        let cast = press_vote_on_comment_as(&pool, &jose, NUMBER, "").await;
        assert_eq!(cast.status, StatusCode::SEE_OTHER);
    }
    for _ in 0..2 {
        let withdrawn = press_withdraw_vote_on_comment_as(&pool, &jose, NUMBER, "").await;
        assert_eq!(withdrawn.status, StatusCode::SEE_OTHER);
    }
    let voting = buffer.text();
    block(&pool, &jose, "spam").await;
    let before_refusals = buffer.text().len();
    press_vote_on_comment_as(&pool, &jose, NUMBER, "").await;
    press_withdraw_vote_on_comment_as(&pool, &jose, NUMBER, "").await;
    drop(guard);

    assert_eq!(
        voting.matches("request finished").count(),
        4,
        "every request is logged: {voting}"
    );
    assert!(!voting.contains(&jose_id), "{voting}");
    assert!(!voting.contains("José"), "{voting}");
    let logs = buffer.text();
    let refusals: Vec<_> = logs[before_refusals..]
        .lines()
        .filter(|line| line.contains("a Blocked Member's Vote was refused"))
        .collect();
    assert_eq!(refusals.len(), 2, "each refusal is logged: {logs}");
    for refused in refusals {
        assert!(refused.contains(&jose_id), "{refused}");
        assert!(!refused.contains(&NUMBER.to_string()), "{refused}");
    }
    // No other line of theirs that has the number has the id: together they would tell the Vote.
    for line in logs.lines() {
        let tells = line.contains(&jose_id) && line.contains(&NUMBER.to_string());
        assert!(!tells, "{line}");
    }
}
