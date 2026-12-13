//! What removing a **Blocked** **Member's** **Votes** leaves in the logs, through the function
//! the `backend` binary calls and the same subscriber it installs, writing to a buffer.
//!
//! A binary of its own with one test, as `vote_logging.rs` is: the subscriber is the test
//! thread's default, and tracing caches per call site whether anything listens, so tests
//! running beside it on other threads without one could hide its lines.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use api::{LogFormat, MemberToBlock, block_by_username, remove_votes_by_username, subscriber};
use serde_json::{Map, Value};
use sqlx::PgPool;

use common::{Buffer, logged_in_member};

/// The one line `buffer` holds whose message is `message`.
fn line_saying(buffer: &Buffer, message: &str) -> Map<String, Value> {
    let mut lines = buffer.lines().into_iter();
    let mut saying = lines.by_ref().filter(|line| line["message"] == message);
    let line = saying
        .next()
        .unwrap_or_else(|| panic!("no line says {message:?}"));
    assert!(saying.next().is_none(), "two lines say {message:?}");
    line
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn removing_votes_logs_the_members_id_and_how_many_and_never_the_username(pool: PgPool) {
    let ana = logged_in_member(&pool, "Ana").await;
    sqlx::query(
        "INSERT INTO problems (title, description, posted_by)
         SELECT 'Problema', '', $1 FROM generate_series(1, 2)",
    )
    .bind(ana.member.id().as_uuid())
    .execute(&pool)
    .await
    .unwrap();
    let jose = logged_in_member(&pool, "José").await;
    let jose_id = jose.member.id().as_uuid();
    sqlx::query(
        "INSERT INTO votes (problem_id, member_id, cast_at) SELECT id, $1, now() FROM problems",
    )
    .bind(jose_id)
    .execute(&pool)
    .await
    .unwrap();
    let block = MemberToBlock::read("jose", "spam", None).unwrap();
    block_by_username(&pool, &common::block_list_key(), &block)
        .await
        .unwrap();
    let buffer = Buffer::default();
    let writer = buffer.clone();
    let guard = tracing::subscriber::set_default(subscriber(LogFormat::Json, "debug", move || {
        writer.clone()
    }));

    let first = remove_votes_by_username(&pool, &common::block_list_key(), "jose").await;
    let again = remove_votes_by_username(&pool, &common::block_list_key(), "jose").await;
    drop(guard);

    assert_eq!((first, again), (Ok(2), Ok(0)));
    let log = buffer.text();
    let removed = line_saying(&buffer, "the Member's Votes are removed");
    assert_eq!(removed["member_id"], jose_id.to_string(), "{log}");
    assert_eq!(removed["votes_removed"], 2, "{log}");
    let none = line_saying(&buffer, "the Member held no Votes; nothing changed");
    assert_eq!(none["member_id"], jose_id.to_string(), "{log}");
    assert_eq!(none["votes_removed"], 0, "{log}");
    assert!(!log.to_lowercase().contains("jos"), "{log}");
}
