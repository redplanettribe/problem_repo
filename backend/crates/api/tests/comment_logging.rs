//! What writing a **Comment** leaves in the logs, written and refused, through the same subscriber
//! the `backend` binary installs, writing to a buffer: never its text nor a **Username**.
//!
//! A binary of its own with one test, for the reason `common/logging.rs` gives.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use domain::comments::application::{SentTo, WriteCommentError};
use domain::members::application::RepositoryError;
use domain::problems::PostNumber;
use sqlx::PgPool;
use time::Duration;

use common::{
    NewProblem, block, capture_logs, hide_comment_by_command, let_comments_age, logged_in_member,
    refuse_comments, with_problem, write_comment_as,
};

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_comment_written_refused_or_failed_logs_neither_its_text_nor_a_username(pool: PgPool) {
    let ana = logged_in_member(&pool, "Anacleta").await;
    let beto = logged_in_member(&pool, "Bertoldo").await;
    block(&pool, &beto, "spam").await;
    with_problem(&pool, &ana, NewProblem::titled("Baches en la avenida")).await;
    let post = SentTo::Post(PostNumber::problem(1));
    let text = "Llamen al 0991234567";
    // At `debug`, below production's `info`, so nothing logged at any level holds either.
    let (guard, buffer) = capture_logs("debug");

    let written = write_comment_as(&pool, &ana, post, text).await.unwrap();
    let comment = written.comment();
    let to_it = SentTo::Comment(comment.number);
    write_comment_as(&pool, &ana, to_it, text).await.unwrap();
    // A repeat, the cap by the minute and, past the ten minutes, a duplicate.
    write_comment_as(&pool, &ana, post, text).await.unwrap();
    write_comment_as(&pool, &ana, post, &text.repeat(2))
        .await
        .unwrap_err();
    let_comments_age(&pool, Duration::minutes(10)).await;
    write_comment_as(&pool, &ana, post, text).await.unwrap_err();
    write_comment_as(&pool, &beto, post, text)
        .await
        .unwrap_err();
    write_comment_as(&pool, &ana, post, &text.repeat(200))
        .await
        .unwrap_err();
    hide_comment_by_command(&pool, comment.number)
        .await
        .unwrap();
    write_comment_as(&pool, &ana, to_it, text)
        .await
        .unwrap_err();
    refuse_comments(&pool).await;
    let failed = write_comment_as(&pool, &ana, post, &text.repeat(2)).await;
    drop(guard);

    assert_eq!(failed, Err(WriteCommentError::Repository(RepositoryError)));
    let logs = buffer.text();
    assert_eq!(buffer.lines_saying("cannot write the Comment").len(), 1);
    for kept_out in ["Llamen", "0991234567", "Anacleta", "Bertoldo", "anacleta"] {
        assert!(!logs.contains(kept_out), "{kept_out:?} in {logs}");
    }
}
