//! In-process tests of the health endpoints, calling the axum `Router` directly.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

use std::time::Duration;

use api::{AppState, router};
use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use sqlx::PgPool;
use sqlx::postgres::PgPoolOptions;
use tower::ServiceExt;

async fn get(pool: PgPool, version: &'static str, uri: &str) -> (StatusCode, Value) {
    let response = router(AppState {
        pool,
        version,
        public_origin: "http://localhost:3000".parse().unwrap(),
        email_sender: api::SenderAdapter::Recording(api::RecordingSender::default()),
        block_list_key: api::BlockListKey::new("not-a-secret").unwrap(),
        image_store: api::StoreAdapter::Memory(api::MemoryStore::default()),
        image_cleaner: api::JpegCleaner::new(),
        repository_hosts: api::HostsAdapter::Sample,
    })
    .oneshot(Request::get(uri).body(Body::empty()).unwrap())
    .await
    .unwrap();
    let status = response.status();
    let body = response.into_body().collect().await.unwrap().to_bytes();
    (status, serde_json::from_slice(&body).unwrap())
}

/// A pool whose database can never be reached, standing in for a stopped `db`.
fn unreachable_pool() -> PgPool {
    PgPoolOptions::new()
        .acquire_timeout(Duration::from_millis(500))
        .connect_lazy("postgres://postgres:postgres@127.0.0.1:1/problem_repo")
        .unwrap()
}

#[tokio::test]
async fn live_reports_the_build_version_without_touching_the_database() {
    let (status, body) = get(unreachable_pool(), "abc1234", "/api/health/live").await;

    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, json!({ "version": "abc1234" }));
}

#[sqlx::test(migrations = false)]
async fn ready_is_ok_when_the_database_answers(pool: PgPool) {
    let (status, body) = get(pool, "dev", "/api/health/ready").await;

    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, json!({ "status": "ready" }));
}

#[tokio::test]
async fn ready_is_unavailable_when_the_database_is_down() {
    let (status, body) = get(unreachable_pool(), "dev", "/api/health/ready").await;

    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(body, json!({ "status": "unavailable" }));
}
