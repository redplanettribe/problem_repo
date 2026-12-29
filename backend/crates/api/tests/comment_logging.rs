//! What writing a **Comment** and a **Reply**, editing one and removing one leaves in the logs, done,
//! refused and failed, through the router and the same subscriber the `backend` binary installs,
//! writing to a buffer: never its text nor a **Username**.
//!
//! A binary of its own with one test, for the reason `common/logging.rs` gives.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use axum::http::StatusCode;
use sqlx::PgPool;
use time::Duration;

use common::{
    PROBLEM, ana_and_two_posts, block, capture_logs, hide_comment_by_command, let_comments_age,
    logged_in_member, press_remove_comment_as, refuse_comments, send_comment_as,
    send_comment_edit_as, send_reply_as, with_comment, with_comments_ago,
};

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_comment_written_edited_removed_refused_or_failed_logs_neither_its_text_nor_a_username(
    pool: PgPool,
) {
    let ana = ana_and_two_posts(&pool).await;
    let anacleta = logged_in_member(&pool, "Anacleta").await;
    let beto = logged_in_member(&pool, "Bertoldo").await;
    block(&pool, &beto, "spam").await;
    let answered = with_comment(&pool, &ana, PROBLEM, "Dígame").await;
    let text = "text=Llamen+al+0991234567";
    let too_long = format!("text={}", "Llamen".repeat(400));
    // At `debug`, below production's `info`, so nothing logged at any level holds either.
    let (guard, buffer) = capture_logs("debug");

    // Each stored, then a repeat, the cap by the minute, a rule of the text and a block.
    let mut answers = vec![
        send_comment_as(&pool, &anacleta, PROBLEM, text).await,
        send_reply_as(&pool, &anacleta, answered, text).await,
        send_comment_as(&pool, &anacleta, PROBLEM, text).await,
        send_comment_as(&pool, &anacleta, PROBLEM, "text=Llamen+a+Marco").await,
        send_reply_as(&pool, &anacleta, answered, &too_long).await,
        send_comment_as(&pool, &beto, PROBLEM, text).await,
    ];
    // Edited, with nothing to change, by a rule of the text and by a block.
    let own = with_comment(&pool, &anacleta, PROBLEM, "Llamen a Luz").await;
    let edits = ["text=Llamen+a+Paz", "text=Llamen+a+Paz", too_long.as_str()];
    for edit in edits {
        answers.push(send_comment_edit_as(&pool, &anacleta, own, edit).await);
    }
    answers.push(send_comment_edit_as(&pool, &beto, own, text).await);
    // A duplicate, a Hidden Comment answered, and the one that fills a cap of the site.
    let_comments_age(&pool, Duration::minutes(10)).await;
    answers.push(send_comment_as(&pool, &anacleta, PROBLEM, text).await);
    hide_comment_by_command(&pool, answered).await.unwrap();
    let to_a_hidden_one = format!("{text}&post=problem-1");
    answers.push(send_reply_as(&pool, &anacleta, answered, &to_a_hidden_one).await);
    with_comments_ago(&pool, &ana, PROBLEM, 195, Duration::minutes(5)).await;
    answers.push(send_comment_as(&pool, &anacleta, PROBLEM, "text=Llamen+ya").await);
    let_comments_age(&pool, Duration::hours(1)).await;
    refuse_comments(&pool).await;
    let failed = send_comment_as(&pool, &anacleta, PROBLEM, "text=Llamen+a+Rosa").await;
    let edit_failed = send_comment_edit_as(&pool, &anacleta, own, "text=Llamen+a+Sol").await;
    // Removed, a second press, and somebody else's.
    for remover in [&anacleta, &anacleta, &beto] {
        answers.push(press_remove_comment_as(&pool, remover, own, PROBLEM, 1).await);
    }
    drop(guard);

    for answer in answers {
        assert_eq!(answer.status, StatusCode::SEE_OTHER);
    }
    for failed in [failed, edit_failed] {
        assert_eq!(failed.status, StatusCode::INTERNAL_SERVER_ERROR);
    }
    let logs = buffer.text();
    for (message, times) in [
        ("a Member wrote a Comment", 2),
        ("a Comment was refused by a cap", 1),
        ("a Blocked Member's Comment was refused", 1),
        (
            "a Comment filled the site-wide cap; commenting is closed until the window rolls over",
            1,
        ),
        ("cannot write the Comment", 1),
        ("a Member edited a Comment", 1),
        ("a Blocked Member's edit of a Comment was refused", 1),
        ("cannot edit the Comment", 1),
        ("a Member removed a Comment", 1),
    ] {
        assert_eq!(
            buffer.lines_saying(message).len(),
            times,
            "{message} in {logs}"
        );
    }
    for kept_out in [
        "Llamen",
        "0991234567",
        "Anacleta",
        "Bertoldo",
        "anacleta",
        "bertoldo",
    ] {
        assert!(!logs.contains(kept_out), "{kept_out:?} in {logs}");
    }
}
