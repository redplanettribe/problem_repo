//! What `backend comment remove` leaves in the logs, through the function the `backend` binary calls
//! and the same subscriber it installs, writing to a buffer.
//!
//! A binary of its own with one test, for the reason `common/logging.rs` gives.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use sqlx::PgPool;

use common::{
    PROBLEM, ana_and_two_posts, capture_logs, logged_in_member, remove_comment_by_command,
    remove_comment_with_replies_by_command, with_comment, with_comment_report, with_reply,
};

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_maintainers_removal_logs_numbers_and_counts_and_never_a_text_or_a_name(pool: PgPool) {
    ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Bertoldo").await;
    let text = "Llamen al 0991234567";
    let first = with_comment(&pool, &beto, PROBLEM, text).await;
    with_reply(&pool, &beto, first, text).await;
    let second = with_comment(&pool, &beto, PROBLEM, "Llamen a Marco").await;
    let reply = with_reply(&pool, &beto, second, text).await;
    for number in [second, reply] {
        with_comment_report(&pool, number).await;
    }
    // At `debug`, below production's `info`, so nothing a removal logs at any level holds text.
    let (guard, buffer) = capture_logs("debug");

    let alone = remove_comment_by_command(&pool, first).await;
    let with_replies = remove_comment_with_replies_by_command(&pool, second).await;
    let again = remove_comment_by_command(&pool, second).await;
    drop(guard);

    alone.unwrap();
    with_replies.unwrap();
    again.unwrap_err();
    let logs = buffer.text();
    for kept_out in ["Llamen", "0991234567", "Marco", "Bertoldo", "bertoldo"] {
        assert!(!logs.contains(kept_out), "{kept_out:?} in {logs}");
    }
    let removals = buffer.lines_saying("a maintainer removed a Comment");
    let expected = [(first, 0, 0, true), (second, 1, 2, false)];
    assert_eq!(removals.len(), expected.len());
    for (line, (number, replies, reports, placeholder)) in removals.iter().zip(expected) {
        assert_eq!(line["number"], number);
        assert_eq!(line["reason"], "spam");
        assert_eq!(line["replies"], replies);
        assert_eq!(line["reports"], reports);
        assert_eq!(line["placeholder"], placeholder);
    }
}
