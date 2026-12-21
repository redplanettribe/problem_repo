//! In-process tests of the health endpoints, calling the axum `Router` directly.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use axum::http::StatusCode;
use serde_json::json;
use sqlx::PgPool;

use common::{Site, TestResponse, read};

#[tokio::test]
async fn live_reports_the_build_version_without_touching_the_database() {
    let TestResponse { status, body, .. } = read(
        &Site::without_a_database().with_version("abc1234"),
        "/api/health/live",
        None,
    )
    .await;

    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, json!({ "version": "abc1234" }));
}

#[sqlx::test(migrations = false)]
async fn ready_is_ok_when_the_database_answers(pool: PgPool) {
    let TestResponse { status, body, .. } = read(&pool, "/api/health/ready", None).await;

    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, json!({ "status": "ready" }));
}

#[tokio::test]
async fn ready_is_unavailable_when_the_database_is_down() {
    let TestResponse { status, body, .. } =
        read(&Site::without_a_database(), "/api/health/ready", None).await;

    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(body, json!({ "status": "unavailable" }));
}
