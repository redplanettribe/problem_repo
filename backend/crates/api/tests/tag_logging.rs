//! What posting a **Problem** with **Categories** and **Tags** leaves in the logs, through the
//! router and the same subscriber the `backend` binary installs, writing to a buffer.
//!
//! A binary of its own with one test: the subscriber is the test thread's default, and tracing
//! caches per call site whether anything listens, so tests running beside it on other threads
//! without one could hide its lines.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use api::{LogFormat, subscriber};
use axum::http::StatusCode;
use sqlx::PgPool;

use common::{Buffer, logged_in_member, post_problem_as};

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_post_is_logged_with_no_tag_and_no_category_it_carried(pool: PgPool) {
    let ana = logged_in_member(&pool, "Ana").await;
    let buffer = Buffer::default();
    let writer = buffer.clone();
    // At `debug`, below production's `info`, so nothing a post logs at any level holds them.
    let guard = tracing::subscriber::set_default(subscriber(LogFormat::Json, "debug", move || {
        writer.clone()
    }));

    let posted = post_problem_as(
        &pool,
        &ana,
        "title=Baches+en+la+calle+Larga&description=Hay+baches+grandes.\
         &category=medio-ambiente&category=tramites&tags=Ciclov%C3%ADa+Norte%2C+Floresta",
    )
    .await;
    let refused = post_problem_as(
        &pool,
        &ana,
        "title=Baches+en+la+calle+Corta&description=Hay+baches.\
         &category=tramites&tags=Rinc%C3%B3n+Sur%2C+%23Mariscal",
    )
    .await;
    drop(guard);

    assert_eq!(posted.status, StatusCode::SEE_OTHER);
    assert_eq!(refused.status, StatusCode::SEE_OTHER);
    let logs = buffer.text();
    assert!(
        logs.contains("a Member posted a Problem"),
        "the post is logged: {logs}"
    );
    for text in [
        "medio-ambiente",
        "Medio ambiente",
        "tramites",
        "Trámites",
        "Ciclov",
        "ciclov",
        "Floresta",
        "floresta",
        "Rinc",
        "rinc",
        "Mariscal",
        "mariscal",
    ] {
        assert!(!logs.contains(text), "{text:?} in {logs}");
    }
}
