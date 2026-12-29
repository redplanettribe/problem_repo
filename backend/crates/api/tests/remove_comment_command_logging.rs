//! What `backend comment remove`, `removals` and `reapply-removals`, and the cleanup of the records
//! they leave, write in the logs, through the functions the `backend` binary calls and the same
//! subscriber it installs, writing to a buffer.
//!
//! A binary of its own with one test, for the reason `common/logging.rs` gives.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use api::{
    CommentRemovals, comment_removals_since, list_comment_removals, reapply_comment_removals,
};
use sqlx::PgPool;
use time::Duration;

use common::{
    PROBLEM, ana_and_two_posts, back_up, block_list_key, capture_logs, empty_store,
    let_comments_age, logged_in_member, remove_comment_by_command,
    remove_comment_with_replies_by_command, restore, with_comment, with_comment_report, with_reply,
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
    let backup = back_up(&pool).await;
    // At `debug`, below production's `info`, so nothing a removal logs at any level holds text.
    let (guard, buffer) = capture_logs("debug");

    let alone = remove_comment_by_command(&pool, first).await;
    let with_replies = remove_comment_with_replies_by_command(&pool, second).await;
    let again = remove_comment_by_command(&pool, second).await;
    let since = comment_removals_since("2000-01-01").unwrap();
    let list = list_comment_removals(&pool, since).await.unwrap();
    restore(&pool, &backup).await;
    let list = CommentRemovals::read(&list).unwrap();
    let reapplied = reapply_comment_removals(&pool, &list).await;
    let_comments_age(&pool, Duration::days(2)).await;
    let cleaned = api::clean_up(&pool, &empty_store(), &block_list_key()).await;
    drop(guard);

    alone.unwrap();
    with_replies.unwrap();
    again.unwrap_err();
    reapplied.unwrap();
    cleaned.unwrap();
    let logs = buffer.text();
    let id = beto.member.id().as_uuid().to_string();
    for kept_out in ["Llamen", "0991234567", "Marco", "Bertoldo", "bertoldo", &id] {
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
    let reapplied = buffer.lines_saying("the removals of Comments are applied again");
    assert_eq!(reapplied.len(), 1);
    assert_eq!(reapplied[0]["listed"], 3);
    assert_eq!(reapplied[0]["removed_again"], 3);
}
