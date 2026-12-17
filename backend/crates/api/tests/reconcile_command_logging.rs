//! What `backend image reconcile` leaves in the logs, through the function the `backend` binary
//! calls and the same subscriber it installs, writing to a buffer: how many rows it dropped,
//! and nothing of which they were nor whose.
//!
//! A binary of its own with one test, as `picture_command_logging.rs` is: the subscriber is
//! the test thread's default, and tracing caches per call site whether anything listens, so
//! tests running beside it on other threads without one could hide its lines.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use api::{LogFormat, MemoryStore, StoreAdapter, reconcile_images, subscriber};
use domain::images::application::ObjectStore;
use sqlx::PgPool;

use common::{Buffer, logged_in_member};

const TITLE: &str = "Falta alumbrado en el parque";
const IMAGE_KEY: &str = "0123456789abcdef0123456789abcdef";
const SOLUTION_IMAGE_KEYS: [&str; 2] = [
    "11111111111111111111111111111111",
    "22222222222222222222222222222222",
];
const PATH: &str = "minka-ec/mapa-basura";
const NAME: &str = "Mapa de la basura";
const AVATAR_KEY: &str = "fedcba9876543210fedcba9876543210";

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_command_logs_how_many_rows_it_dropped_and_nothing_of_whose(pool: PgPool) {
    let ana = logged_in_member(&pool, "Ana").await;
    sqlx::query(
        "INSERT INTO problems (title, description, posted_by)
         VALUES ($1, 'Desde marzo no hay luz.', $2)",
    )
    .bind(TITLE)
    .bind(ana.member.id().as_uuid())
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO problem_images (key, problem_id, width, height, added_at)
         SELECT $1, id, 1600, 1200, now() FROM problems",
    )
    .bind(IMAGE_KEY)
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "WITH solution AS (
             INSERT INTO solutions (host, host_repository_id, path, name, description, posted_by,
                                    created_at, updated_at)
             VALUES ('github.com', 1, $2, $3, 'Así.', $4, now(), now())
             RETURNING id
         )
         INSERT INTO problem_images (key, solution_id, width, height, added_at)
         SELECT key, id, 1600, 1200, now() FROM solution, unnest($1::text[]) AS key",
    )
    .bind(SOLUTION_IMAGE_KEYS)
    .bind(PATH)
    .bind(NAME)
    .bind(ana.member.id().as_uuid())
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query("UPDATE members SET avatar_key = $1")
        .bind(AVATAR_KEY)
        .execute(&pool)
        .await
        .unwrap();
    // One object of no row's, so the store is not empty and every row is dropped.
    let store = StoreAdapter::Memory(MemoryStore::default());
    store
        .put(
            "avatars/00000000000000000000000000000000.jpg",
            b"jpeg".to_vec(),
        )
        .await
        .unwrap();
    let buffer = Buffer::default();
    let writer = buffer.clone();
    // At `debug`, below production's `info`, so nothing the command logs at any level names
    // what it dropped.
    let guard = tracing::subscriber::set_default(subscriber(LogFormat::Json, "debug", move || {
        writer.clone()
    }));

    let reconciled = reconcile_images(&pool, &store).await;
    drop(guard);

    reconciled.unwrap();
    let logs = buffer.text();
    for text in [
        TITLE,
        "Ana",
        "\"ana\"",
        PATH,
        NAME,
        IMAGE_KEY,
        SOLUTION_IMAGE_KEYS[0],
        SOLUTION_IMAGE_KEYS[1],
        AVATAR_KEY,
        &ana.member.id().to_string(),
    ] {
        assert!(!logs.contains(text), "{text:?} in {logs}");
    }
    let lines = buffer.lines();
    let line = lines
        .iter()
        .find(|line| line["message"] == "the rows whose picture is missing are dropped")
        .unwrap_or_else(|| panic!("the line is logged: {logs}"));
    assert_eq!(line["level"], "info");
    assert_eq!(line["images_dropped"], 3);
    assert_eq!(line["images_of_problems"], 1);
    assert_eq!(line["images_of_solutions"], 2);
    assert_eq!(line["avatars_cleared"], 1);
}
