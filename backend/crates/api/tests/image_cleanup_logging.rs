//! What the hourly cleanup's step for pictures leaves in the logs, through its public entry and
//! the same subscriber the `backend` binary installs, writing to a buffer: how many objects it
//! deleted, and nothing of whose they were; and a store that fails, at error.
//!
//! A binary of its own: the subscriber is the test thread's default, and tracing caches per
//! call site whether anything listens, so tests running beside it on other threads without one
//! could hide its lines.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use api::{LogFormat, MemoryStore, StoreAdapter, subscriber};
use domain::images::application::ObjectStore;
use serde_json::{Map, Value};
use sqlx::PgPool;
use time::Duration;

use common::{Buffer, logged_in_member};

/// The title of the **Problem** whose **Image's** object is left with no row.
const TITLE: &str = "Falta alumbrado en el parque";

/// The key of the **Image** the **Problem** held.
const KEY: &str = "0123456789abcdef0123456789abcdef";

/// The line of a cleanup that finished.
const DELETED: &str = "the cleanup deleted the pictures no row points at";

/// Runs the hourly cleanup with `store` as the store, and answers whether it finished and the
/// lines it logged.
async fn clean_up_logged(pool: &PgPool, store: &MemoryStore) -> (bool, Buffer) {
    let buffer = Buffer::default();
    let writer = buffer.clone();
    let guard = tracing::subscriber::set_default(subscriber(LogFormat::Json, "info", move || {
        writer.clone()
    }));
    let outcome = api::clean_up(
        pool,
        &StoreAdapter::Memory(store.clone()),
        &common::block_list_key(),
    )
    .await;
    drop(guard);
    (outcome.is_ok(), buffer)
}

/// The lines of `buffer` whose message is `message`.
fn lines_saying(buffer: &Buffer, message: &str) -> Vec<Map<String, Value>> {
    buffer
        .lines()
        .into_iter()
        .filter(|line| line["message"] == message)
        .collect()
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_cleanup_logs_how_many_objects_it_deleted_and_a_failing_store_at_error(pool: PgPool) {
    let ana = logged_in_member(&pool, "Ana").await;
    sqlx::query(
        "INSERT INTO problems (title, description, posted_by) VALUES ($1, 'Desde marzo.', $2)",
    )
    .bind(TITLE)
    .bind(ana.member.id().as_uuid())
    .execute(&pool)
    .await
    .unwrap();
    // The objects of an Image whose row is gone, and of an Avatar Ana replaced.
    let store = MemoryStore::default();
    let adapter = StoreAdapter::Memory(store.clone());
    for object in [
        format!("images/{KEY}/1600.jpg"),
        format!("images/{KEY}/400.jpg"),
        format!("avatars/{KEY}.jpg"),
    ] {
        adapter.put(&object, b"jpeg".to_vec()).await.unwrap();
    }
    store.let_time_pass(Duration::hours(2));

    let (finished, buffer) = clean_up_logged(&pool, &store).await;

    assert!(finished);
    let deleted = lines_saying(&buffer, DELETED);
    assert_eq!(deleted.len(), 1, "{}", buffer.text());
    assert_eq!(deleted[0]["level"], "info");
    assert_eq!(deleted[0]["deleted"], 3);
    let logs = buffer.text();
    let id = ana.member.id().to_string();
    for owner in ["Ana", "ana", TITLE, KEY, &id] {
        assert!(!logs.contains(owner), "the log names {owner}: {logs}");
    }

    store.fail();
    let (finished, buffer) = clean_up_logged(&pool, &store).await;

    assert!(!finished);
    let failed = lines_saying(
        &buffer,
        "the cleanup could not delete the pictures no row points at",
    );
    assert_eq!(failed.len(), 1, "{}", buffer.text());
    assert_eq!(failed[0]["level"], "error");
    assert_eq!(failed[0]["deleted"], 0);
}
