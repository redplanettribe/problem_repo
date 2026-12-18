//! The hourly cleanup's step for pictures (spec #281, "The cleanup and the commands"), through
//! its public entry on a freshly migrated Postgres per test with the memory store: the objects
//! no row points at are deleted once they are more than an hour old, and the log of uploads is
//! pruned of the rows no cap counts. What the store holds only the store shows.
//!
//! Its log line is in `image_cleanup_logging.rs`.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use api::{MemoryStore, StoreAdapter};
use axum::http::{Method, StatusCode};
use domain::images::application::ObjectStore;
use serde_json::Value;
use sqlx::PgPool;
use time::Duration;

use common::{LoggedIn, let_time_pass, logged_in_member, send};

/// The key of the **Image** a row points at.
const IMAGE: &str = "0123456789abcdef0123456789abcdef";

/// The key of the **Avatar** a **Member** has.
const AVATAR: &str = "fedcba9876543210fedcba9876543210";

/// Just over the hour an object no row points at is kept for.
const OVER_AN_HOUR: Duration = Duration::minutes(61);

/// Puts an object under each of `keys` in `store`.
async fn put(store: &MemoryStore, keys: &[&str]) {
    let adapter = StoreAdapter::Memory(store.clone());
    for key in keys {
        adapter.put(key, b"jpeg".to_vec()).await.unwrap();
    }
}

/// The key of every object `store` holds, in order.
async fn stored_keys(store: &MemoryStore) -> Vec<String> {
    let adapter = StoreAdapter::Memory(store.clone());
    let mut keys: Vec<_> = adapter
        .list()
        .await
        .unwrap()
        .into_iter()
        .map(|object| object.key)
        .collect();
    keys.sort();
    keys
}

/// Runs the hourly cleanup with `store` as the store.
async fn clean_up(pool: &PgPool, store: &MemoryStore) -> Result<(), api::CleanUpError> {
    api::clean_up(
        pool,
        &StoreAdapter::Memory(store.clone()),
        &common::block_list_key(),
    )
    .await
}

/// Stores the **Problem** numbered 1, posted by `poster` an hour ago, with the **Image** keyed
/// [`IMAGE`].
async fn problem_with_an_image(pool: &PgPool, poster: &LoggedIn) {
    sqlx::query(
        "WITH problem AS (
             INSERT INTO problems (title, description, posted_by, created_at, updated_at)
             VALUES ('Falta alumbrado en el parque', 'Desde marzo no hay luz.', $2,
                     now() - interval '1 hour', now() - interval '1 hour')
             RETURNING id
         )
         INSERT INTO problem_images (key, problem_id, width, height, added_at)
         SELECT $1, id, 1600, 1200, now() FROM problem",
    )
    .bind(IMAGE)
    .bind(poster.member.id().as_uuid())
    .execute(pool)
    .await
    .unwrap();
}

/// Logs `count` uploads of **Images** by `member`, uploaded `ago` (Postgres syntax) before now.
async fn uploads(pool: &PgPool, member: &LoggedIn, count: i32, ago: &str) {
    sqlx::query(
        "INSERT INTO picture_uploads (kind, member_id, uploaded_at)
         SELECT 'image', $1, now() - $3::interval FROM generate_series(1, $2)",
    )
    .bind(member.member.id().as_uuid())
    .bind(count)
    .bind(ago)
    .execute(pool)
    .await
    .unwrap();
}

/// How many rows the log of uploads holds.
async fn logged_uploads(pool: &PgPool) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM picture_uploads")
        .fetch_one(pool)
        .await
        .unwrap()
}

/// What the poster of the **Problem** numbered 1 reads of adding one more **Image** to it.
async fn image_adding(pool: &PgPool, poster: &LoggedIn) -> Value {
    let response = send(
        pool,
        Method::GET,
        "/api/v1/problems/1",
        Some(&poster.cookie),
    )
    .await;
    assert_eq!(response.status, StatusCode::OK);
    response.body["imageAdding"].clone()
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn an_object_no_row_points_at_is_deleted_once_it_is_more_than_an_hour_old(pool: PgPool) {
    let store = MemoryStore::default();
    put(&store, &["images/old/1600.jpg", "avatars/old.jpg"]).await;
    store.let_time_pass(OVER_AN_HOUR);
    put(&store, &["images/young/1600.jpg", "images/young/400.jpg"]).await;
    store.let_time_pass(Duration::minutes(59));

    clean_up(&pool, &store).await.unwrap();

    assert_eq!(
        stored_keys(&store).await,
        ["images/young/1600.jpg", "images/young/400.jpg"]
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_objects_of_a_solutions_image_are_kept_at_any_age(pool: PgPool) {
    // The cleanup reads every key of the one table and asks nothing of the post, so the release
    // that knows no Image of a Solution spares them too after a rollback (ADR 0024).
    let ana = logged_in_member(&pool, "Ana").await;
    sqlx::query(
        "WITH solution AS (
             INSERT INTO solutions
                 (host, host_repository_id, path, name, description, posted_by, created_at,
                  updated_at)
             VALUES ('github.com', 1, 'ana/mapa-basura', 'Mapa de la basura',
                     'Dice cuándo pasa el camión', $2, now(), now())
             RETURNING id
         )
         INSERT INTO problem_images (key, solution_id, width, height, added_at)
         SELECT $1, id, 1600, 1200, now() FROM solution",
    )
    .bind(IMAGE)
    .bind(ana.member.id().as_uuid())
    .execute(&pool)
    .await
    .unwrap();
    let store = MemoryStore::default();
    let objects = [
        format!("images/{IMAGE}/1600.jpg"),
        format!("images/{IMAGE}/400.jpg"),
    ];
    put(&store, &[&objects[0], &objects[1], "images/old/1600.jpg"]).await;
    store.let_time_pass(OVER_AN_HOUR);

    clean_up(&pool, &store).await.unwrap();

    let mut kept = objects.to_vec();
    kept.sort();
    assert_eq!(stored_keys(&store).await, kept);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_objects_of_a_live_image_and_of_a_live_avatar_are_kept_at_any_age(pool: PgPool) {
    let ana = logged_in_member(&pool, "Ana").await;
    problem_with_an_image(&pool, &ana).await;
    sqlx::query("UPDATE members SET avatar_key = $1 WHERE id = $2")
        .bind(AVATAR)
        .bind(ana.member.id().as_uuid())
        .execute(&pool)
        .await
        .unwrap();
    let held = [
        format!("avatars/{AVATAR}.jpg"),
        format!("images/{IMAGE}/1600.jpg"),
        format!("images/{IMAGE}/400.jpg"),
    ];
    let store = MemoryStore::default();
    put(&store, &held.each_ref().map(String::as_str)).await;
    // Another key's objects under the names the held ones have.
    put(
        &store,
        &[
            &format!("avatars/{IMAGE}.jpg"),
            &format!("images/{AVATAR}/1600.jpg"),
        ],
    )
    .await;
    store.let_time_pass(Duration::days(400));

    clean_up(&pool, &store).await.unwrap();

    assert_eq!(stored_keys(&store).await, held);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_uploads_older_than_a_day_are_forgotten_and_the_caps_count_the_same(pool: PgPool) {
    let ana = logged_in_member(&pool, "Ana").await;
    problem_with_an_image(&pool, &ana).await;
    // Ana's first day: three uploads in it reach her cap; the older ones count toward nothing.
    uploads(&pool, &ana, 3, "12 hours").await;
    uploads(&pool, &ana, 5, "1 day 1 minute").await;
    let before = image_adding(&pool, &ana).await;

    clean_up(&pool, &MemoryStore::default()).await.unwrap();

    assert_eq!(logged_uploads(&pool).await, 3);
    assert_eq!(before["refusal"], "firstDay");
    assert_eq!(image_adding(&pool, &ana).await, before);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_store_that_fails_fails_the_cleanup_and_the_other_cleanups_still_run(pool: PgPool) {
    let ana = logged_in_member(&pool, "Ana").await;
    uploads(&pool, &ana, 2, "2 days").await;
    let_time_pass(&pool, "90 days").await;
    let store = MemoryStore::default();
    put(&store, &["avatars/old.jpg"]).await;
    store.let_time_pass(OVER_AN_HOUR);
    store.fail();

    let outcome = clean_up(&pool, &store).await;

    assert!(outcome.is_err());
    let sessions: i64 = sqlx::query_scalar("SELECT count(*) FROM sessions")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(sessions, 0, "the Members' cleanup ran");
    assert_eq!(
        logged_uploads(&pool).await,
        0,
        "the log of uploads was pruned"
    );
}
