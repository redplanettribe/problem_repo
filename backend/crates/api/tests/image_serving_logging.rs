//! What fetching an **Image** whose object the store lacks leaves in the logs, through the
//! router and the same subscriber the `backend` binary installs, writing to a buffer.
//!
//! A binary of its own with one test: the subscriber is the test thread's default, and tracing
//! caches per call site whether anything listens, so tests running beside it on other threads
//! without one could hide its lines.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use api::{LogFormat, subscriber};
use axum::body::Body;
use axum::http::{Method, StatusCode};
use sqlx::PgPool;

use common::{Buffer, NODE_PEER, Site, from_the_site};

/// The key of the **Image** whose objects the store never received.
const KEY: &str = "0123456789abcdef0123456789abcdef";

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn an_image_the_store_lacks_is_logged_with_its_key(pool: PgPool) {
    // A row whose objects are gone, as after a database restored from before they were deleted.
    sqlx::query(
        "WITH problem AS (
             INSERT INTO problems (title, description)
             VALUES ('Falta alumbrado en el parque', 'Desde marzo no hay luz.')
             RETURNING id
         )
         INSERT INTO problem_images (key, problem_id, width, height, added_at)
         SELECT $1, id, 1600, 1200, now() FROM problem",
    )
    .bind(KEY)
    .execute(&pool)
    .await
    .unwrap();
    let buffer = Buffer::default();
    let writer = buffer.clone();
    let guard = tracing::subscriber::set_default(subscriber(LogFormat::Json, "info", move || {
        writer.clone()
    }));

    let request = from_the_site(Method::GET, &format!("/api/v1/images/{KEY}/1600.jpg"))
        .body(Body::empty())
        .unwrap();
    let response = Site::new(&pool).send_from(NODE_PEER, request).await;
    drop(guard);

    assert_eq!(response.status, StatusCode::SERVICE_UNAVAILABLE);
    let logs = buffer.text();
    let lacked: Vec<_> = buffer
        .lines()
        .into_iter()
        .filter(|line| line["message"] == "the store lacks a picture its row names")
        .collect();
    assert_eq!(lacked.len(), 1, "{logs}");
    assert_eq!(lacked[0]["key"], KEY);
    assert_eq!(lacked[0]["object"], format!("images/{KEY}/1600.jpg"));
    assert_eq!(lacked[0]["level"], "error");
}
