//! What deleting an **Image** leaves in the logs when the store fails to delete its objects,
//! through the router and the same subscriber the `backend` binary installs, writing to a
//! buffer: the deletion stands and is logged with the Member, the number and the key, and
//! each object left for the hourly cleanup is logged with its key.
//!
//! A binary of its own with one test: the subscriber is the test thread's default, and tracing
//! caches per call site whether anything listens, so tests running beside it on other threads
//! without one could hide its lines.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use api::{LogFormat, StoreAdapter, subscriber};
use axum::body::Body;
use axum::http::{Method, StatusCode, header};
use domain::images::application::ObjectStore;
use sqlx::PgPool;

use common::{Buffer, NODE_PEER, Site, from_the_site, logged_in_member};

/// The key of the **Image** the test deletes.
const KEY: &str = "0123456789abcdef0123456789abcdef";

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_deletion_is_logged_and_so_is_each_object_a_failing_store_left(pool: PgPool) {
    let ana = logged_in_member(&pool, "Ana").await;
    sqlx::query(
        "WITH problem AS (
             INSERT INTO problems (title, description, posted_by)
             VALUES ('Falta alumbrado en el parque', 'Desde marzo no hay luz.', $2)
             RETURNING id
         )
         INSERT INTO problem_images (key, problem_id, width, height, added_at)
         SELECT $1, id, 1600, 1200, now() FROM problem",
    )
    .bind(KEY)
    .bind(ana.member.id().as_uuid())
    .execute(&pool)
    .await
    .unwrap();
    let site = Site::new(&pool);
    let store = StoreAdapter::Memory(site.images.clone());
    for size in ["1600", "400"] {
        let object = format!("images/{KEY}/{size}.jpg");
        store.put(&object, b"jpeg".to_vec()).await.unwrap();
    }
    site.images.fail();
    let buffer = Buffer::default();
    let writer = buffer.clone();
    let guard = tracing::subscriber::set_default(subscriber(LogFormat::Json, "info", move || {
        writer.clone()
    }));

    let request = from_the_site(
        Method::POST,
        &format!("/api/v1/problems/1/images/{KEY}/delete"),
    )
    .header(header::COOKIE, &ana.cookie)
    .body(Body::empty())
    .unwrap();
    let response = site.send_from(NODE_PEER, request).await;
    drop(guard);

    assert_eq!(response.status, StatusCode::SEE_OTHER);
    let rows: i64 = sqlx::query_scalar("SELECT count(*) FROM problem_images")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(rows, 0);
    let logs = buffer.text();
    let failed: Vec<_> = buffer
        .lines()
        .into_iter()
        .filter(|line| line["level"] == "error")
        .collect();
    let objects: Vec<_> = failed.iter().map(|line| line["key"].clone()).collect();
    assert_eq!(
        objects,
        [
            format!("images/{KEY}/1600.jpg"),
            format!("images/{KEY}/400.jpg")
        ],
        "{logs}"
    );
    for line in &failed {
        assert_eq!(line["operation"], "delete", "{logs}");
    }
    let deleted = buffer
        .lines()
        .into_iter()
        .find(|line| line["message"] == "a Member deleted an Image")
        .unwrap_or_else(|| panic!("the deletion is logged: {logs}"));
    assert_eq!(deleted["member_id"], ana.member.id().to_string().as_str());
    assert_eq!(deleted["number"], 1);
    assert_eq!(deleted["key"], KEY);
    assert_eq!(deleted["level"], "info");
}
