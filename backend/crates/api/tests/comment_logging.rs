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

use common::{
    NewProblem, block, capture_logs, logged_in_member, refuse_comments, with_problem,
    write_comment_as, write_comment_hide,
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

    let comment = write_comment_as(&pool, &ana, post, text).await.unwrap();
    let answer = SentTo::Comment(comment.number);
    write_comment_as(&pool, &ana, answer, text).await.unwrap();
    write_comment_as(&pool, &beto, post, text)
        .await
        .unwrap_err();
    write_comment_as(&pool, &ana, post, &text.repeat(200))
        .await
        .unwrap_err();
    write_comment_hide(&pool, comment.number).await;
    write_comment_as(&pool, &ana, answer, text)
        .await
        .unwrap_err();
    refuse_comments(&pool).await;
    let failed = write_comment_as(&pool, &ana, post, text).await;
    drop(guard);

    assert_eq!(failed, Err(WriteCommentError::Repository(RepositoryError)));
    let logs = buffer.text();
    assert_eq!(buffer.lines_saying("cannot write the Comment").len(), 1);
    for kept_out in ["Llamen", "0991234567", "Anacleta", "Bertoldo", "anacleta"] {
        assert!(!logs.contains(kept_out), "{kept_out:?} in {logs}");
    }
}
