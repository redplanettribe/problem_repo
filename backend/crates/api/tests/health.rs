//! In-process tests of the health endpoints, calling the axum `Router` directly.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use serde_json::{Value, json};
use sqlx::PgPool;

use common::{NODE_PEER, Site};

/// What `site` answers to a probe of `uri`, which carries no `sec-fetch-site`.
async fn get(site: Site, uri: &str) -> (StatusCode, Value) {
    let response = site
        .send_from(NODE_PEER, Request::get(uri).body(Body::empty()).unwrap())
        .await;
    (response.status, response.body)
}

#[tokio::test]
async fn live_reports_the_build_version_without_touching_the_database() {
    let (status, body) = get(
        Site::without_a_database().with_version("abc1234"),
        "/api/health/live",
    )
    .await;

    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, json!({ "version": "abc1234" }));
}

#[sqlx::test(migrations = false)]
async fn ready_is_ok_when_the_database_answers(pool: PgPool) {
    let (status, body) = get(Site::new(&pool), "/api/health/ready").await;

    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, json!({ "status": "ready" }));
}

#[tokio::test]
async fn ready_is_unavailable_when_the_database_is_down() {
    let (status, body) = get(Site::without_a_database(), "/api/health/ready").await;

    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(body, json!({ "status": "unavailable" }));
}
