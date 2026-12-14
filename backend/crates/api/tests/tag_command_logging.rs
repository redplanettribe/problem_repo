//! What `backend tag refuse`, `backend tag allow` and `backend tag merge` leave in the logs,
//! through the functions the `backend` binary calls and the same subscriber it installs,
//! writing to a buffer. Unlike every other line about a **Tag**, these name it: a maintainer
//! typed it (spec #311).
//!
//! A binary of its own with one test, as `remove_command_logging.rs` is: the subscriber is the
//! test thread's default, and tracing caches per call site whether anything listens, so tests
//! running beside it on other threads without one could hide its lines.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use api::{
    LogFormat, TagToMerge, allow_tag_by_name, merge_tag_by_name, refuse_tag_by_name, subscriber,
    tag_given,
};
use sqlx::PgPool;

use common::{Buffer, logged_in_member, post_problem_as};

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn each_command_logs_the_tag_it_was_given_and_how_many_problems_it_touched(pool: PgPool) {
    let ana = logged_in_member(&pool, "Ana").await;
    post_problem_as(
        &pool,
        &ana,
        "title=Falta+alumbrado&description=Desde+marzo.&category=seguridad\
         &tags=basuras%2C+groseria",
    )
    .await;
    let buffer = Buffer::default();
    let writer = buffer.clone();
    let guard = tracing::subscriber::set_default(subscriber(LogFormat::Json, "info", move || {
        writer.clone()
    }));

    refuse_tag_by_name(&pool, &tag_given("Grosería").unwrap())
        .await
        .unwrap();
    allow_tag_by_name(&pool, &tag_given("groseria").unwrap())
        .await
        .unwrap();
    merge_tag_by_name(&pool, &TagToMerge::read("basuras", "Basura").unwrap())
        .await
        .unwrap();
    drop(guard);

    let lines = buffer.lines();
    let line = |message: &str| {
        lines
            .iter()
            .find(|line| line["message"] == message)
            .unwrap_or_else(|| panic!("{message:?} is logged: {}", buffer.text()))
            .clone()
    };
    let refused = line("a maintainer refused a Tag");
    assert_eq!(refused["tag"], "grosería");
    assert_eq!(refused["problems"], 1);
    assert_eq!(line("a maintainer allowed a Tag")["tag"], "groseria");
    let merged = line("a maintainer merged a Tag");
    assert_eq!(merged["from"], "basuras");
    assert_eq!(merged["into"], "basura");
    assert_eq!(merged["problems"], 1);
}
