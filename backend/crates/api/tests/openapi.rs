//! The API contract: the committed `backend/openapi.json` is what the code generates and what
//! the API serves, so the frontend's generated types never drift from the handlers.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

use std::time::Duration;

use api::{AppState, TrustedProxies, openapi_json, router};
use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use http_body_util::BodyExt;
use serde_json::Value;
use sqlx::postgres::PgPoolOptions;
use tower::ServiceExt;

const COMMITTED: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../openapi.json");

fn committed() -> String {
    std::fs::read_to_string(COMMITTED).expect("backend/openapi.json is committed")
}

#[test]
fn the_committed_document_is_up_to_date() {
    assert!(
        openapi_json().unwrap() == committed(),
        "backend/openapi.json is stale; run `just gen` and commit the result"
    );
}

#[tokio::test]
async fn the_api_serves_the_committed_document() {
    // Serving the document never touches the database.
    let pool = PgPoolOptions::new()
        .acquire_timeout(Duration::from_millis(500))
        .connect_lazy("postgres://postgres:postgres@127.0.0.1:1/problem_repo")
        .unwrap();
    let response = router(AppState {
        pool,
        version: "dev",
        trusted_proxies: TrustedProxies::default(),
    })
    .oneshot(
        Request::get("/api/v1/openapi.json")
            .body(Body::empty())
            .unwrap(),
    )
    .await
    .unwrap();

    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response.headers()[header::CONTENT_TYPE], "application/json");
    let body = response.into_body().collect().await.unwrap().to_bytes();
    let served: Value = serde_json::from_slice(&body).unwrap();
    let committed: Value = serde_json::from_str(&committed()).unwrap();
    assert_eq!(served, committed);
}

#[test]
fn the_document_describes_the_health_and_problems_endpoints() {
    let document: Value = serde_json::from_str(&openapi_json().unwrap()).unwrap();
    let paths = document["paths"].as_object().unwrap();
    let mut names: Vec<&str> = paths.keys().map(String::as_str).collect();
    names.sort_unstable();

    assert_eq!(
        names,
        ["/api/health/live", "/api/health/ready", "/api/v1/problems"]
    );
}
