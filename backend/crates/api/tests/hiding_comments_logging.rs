//! What `backend comment hide` and `backend comment unhide` leave in the logs, through the functions
//! the `backend` binary calls and the same subscriber it installs, writing to a buffer.
//!
//! A binary of its own with one test, for the reason `common/logging.rs` gives.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use api::{CommentToHide, hide_comment_by_number};
use serde_json::json;
use sqlx::PgPool;

use common::{
    PROBLEM, ana_and_two_posts, capture_logs, hide_comment_by_command, logged_in_member,
    unhide_comment_by_command, unhide_comment_with_replies_by_command, with_comment, with_reply,
};

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_hide_and_an_unhide_log_numbers_and_counts_and_never_a_text_a_note_or_a_name(
    pool: PgPool,
) {
    ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Bertoldo").await;
    let comment = with_comment(&pool, &beto, PROBLEM, "Llamen al 0991234567").await;
    for text in ["Llamen a Marco", "Llamen ya"] {
        with_reply(&pool, &beto, comment, text).await;
    }
    let hide = |note| CommentToHide::read(&comment.to_string(), "personal-data", note).unwrap();
    // At `debug`, below production's `info`, so nothing the commands log at any level holds text.
    let (guard, buffer) = capture_logs("debug");

    let with_replies = hide(Some("Marco vende rifas")).with_replies();
    hide_comment_by_number(&pool, &with_replies).await.unwrap();
    hide_comment_by_command(&pool, comment).await.unwrap_err();
    unhide_comment_with_replies_by_command(&pool, comment)
        .await
        .unwrap();
    hide_comment_by_number(&pool, &hide(Some("  ")))
        .await
        .unwrap();
    unhide_comment_by_command(&pool, comment).await.unwrap();
    drop(guard);

    let logs = buffer.text();
    for kept_out in [
        "Llamen",
        "0991234567",
        "Marco",
        "rifas",
        "Bertoldo",
        "bertoldo",
    ] {
        assert!(!logs.contains(kept_out), "{kept_out:?} in {logs}");
    }
    let logged = |message: &str, fields: [&str; 5]| -> Vec<_> {
        let lines = buffer.lines_saying(message);
        let lines = lines.iter();
        lines
            .map(|line| json!(fields.map(|field| line.get(field).cloned())))
            .collect()
    };
    assert_eq!(
        logged(
            "the Comment is Hidden",
            ["level", "number", "reason", "noted", "replies"]
        ),
        [(true, 2), (false, 0)].map(|(noted, replies)| json!([
            "info",
            comment,
            "personal-data",
            noted,
            replies
        ]))
    );
    assert_eq!(
        logged(
            "the Comment is shown again",
            ["level", "number", "hidden_for", "member_id", "replies"]
        ),
        [2, 0].map(|replies| json!(["info", comment, "personal-data", null, replies]))
    );
}
