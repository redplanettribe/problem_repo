//! In-process tests of the CSRF check (ADR 0011), calling the axum `Router` directly.
//!
//! A request the check lets through reaches the router: posting a **Problem** with no session
//! cookie is sent to the login page with a `303` before anything reads the database, and an
//! unknown path is answered `404`. A refused one is answered `403` before the router sees it.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

use std::time::Duration;

use api::{AppState, router};
use axum::body::Body;
use axum::http::{Method, Request, StatusCode, header};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use sqlx::postgres::PgPoolOptions;
use tower::ServiceExt;

const PUBLIC_ORIGIN: &str = "https://soluciones.example";
const PROBLEMS: &str = "/api/v1/problems";

/// The response to `method` on `uri` carrying `headers`. The check never touches the database,
/// and neither does any request these tests let through.
async fn send(method: Method, uri: &str, headers: &[(&str, &str)]) -> axum::response::Response {
    let pool = PgPoolOptions::new()
        .acquire_timeout(Duration::from_millis(500))
        .connect_lazy("postgres://postgres:postgres@127.0.0.1:1/problem_repo")
        .unwrap();
    let mut request = Request::builder().method(method).uri(uri);
    for (name, value) in headers {
        request = request.header(*name, *value);
    }
    router(AppState {
        pool,
        version: "dev",
        public_origin: PUBLIC_ORIGIN.parse().unwrap(),
        email_sender: api::SenderAdapter::Recording(api::RecordingSender::default()),
        block_list_key: api::BlockListKey::new("not-a-secret").unwrap(),
        image_store: api::StoreAdapter::Memory(api::MemoryStore::default()),
        image_cleaner: api::JpegCleaner::new(),
        repository_hosts: api::HostsAdapter::Sample,
    })
    .oneshot(request.body(Body::empty()).unwrap())
    .await
    .unwrap()
}

async fn post(headers: &[(&str, &str)]) -> StatusCode {
    send(Method::POST, PROBLEMS, headers).await.status()
}

#[tokio::test]
async fn a_same_origin_write_reaches_the_router() {
    let status = post(&[("sec-fetch-site", "same-origin")]).await;

    assert_eq!(status, StatusCode::SEE_OTHER);
}

#[tokio::test]
async fn a_cross_site_write_is_refused_with_problem_details() {
    let response = send(Method::POST, PROBLEMS, &[("sec-fetch-site", "cross-site")]).await;

    assert_eq!(response.status(), StatusCode::FORBIDDEN);
    assert_eq!(
        response.headers()[header::CONTENT_TYPE],
        "application/problem+json"
    );
    let body = response.into_body().collect().await.unwrap().to_bytes();
    assert_eq!(
        serde_json::from_slice::<Value>(&body).unwrap(),
        json!({
            "type": "about:blank",
            "title": "Forbidden",
            "status": 403,
            "detail": "the request did not come from this site",
        })
    );
}

#[tokio::test]
async fn a_write_from_anywhere_but_the_same_origin_is_refused() {
    for site in ["same-site", "none", "", "SAME-ORIGIN"] {
        let status = post(&[("sec-fetch-site", site)]).await;

        assert_eq!(status, StatusCode::FORBIDDEN, "{site:?}");
    }
}

#[tokio::test]
async fn a_cross_site_write_is_refused_even_when_origin_is_the_public_origin() {
    let status = post(&[("sec-fetch-site", "cross-site"), ("origin", PUBLIC_ORIGIN)]).await;

    assert_eq!(status, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn a_write_with_sec_fetch_site_sent_twice_is_refused() {
    let status = post(&[
        ("sec-fetch-site", "same-origin"),
        ("sec-fetch-site", "cross-site"),
    ])
    .await;

    assert_eq!(status, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn without_sec_fetch_site_a_write_from_the_public_origin_reaches_the_router() {
    let status = post(&[("origin", PUBLIC_ORIGIN)]).await;

    assert_eq!(status, StatusCode::SEE_OTHER);
}

#[tokio::test]
async fn without_sec_fetch_site_a_write_from_another_origin_is_refused() {
    for origin in [
        "https://evil.example",
        "http://soluciones.example",
        "https://soluciones.example:8443",
        "https://soluciones.example.evil.example",
        "null",
    ] {
        let status = post(&[("origin", origin)]).await;

        assert_eq!(status, StatusCode::FORBIDDEN, "{origin}");
    }
}

#[tokio::test]
async fn a_write_with_neither_header_is_refused() {
    assert_eq!(post(&[]).await, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn the_forwarded_host_is_never_trusted() {
    let status = post(&[
        ("origin", "https://evil.example"),
        ("host", "evil.example"),
        ("x-forwarded-host", "evil.example"),
    ])
    .await;

    assert_eq!(status, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn every_non_safe_method_is_checked() {
    for method in [Method::POST, Method::PUT, Method::PATCH, Method::DELETE] {
        let response = send(method.clone(), PROBLEMS, &[]).await;

        assert_eq!(response.status(), StatusCode::FORBIDDEN, "{method}");
    }
}

#[tokio::test]
async fn a_write_to_an_unknown_path_is_checked_too() {
    let refused = send(Method::POST, "/api/v1/nothing", &[]).await;
    let allowed = send(
        Method::POST,
        "/api/v1/nothing",
        &[("sec-fetch-site", "same-origin")],
    )
    .await;

    assert_eq!(refused.status(), StatusCode::FORBIDDEN);
    assert_eq!(allowed.status(), StatusCode::NOT_FOUND);
}

/// What a write is refused with: no headers, a cross-site browser, another origin.
const REFUSED_ON_A_WRITE: [&[(&str, &str)]; 3] = [
    &[],
    &[("sec-fetch-site", "cross-site")],
    &[("origin", "https://evil.example")],
];

#[tokio::test]
async fn a_read_is_answered_whatever_its_headers_say() {
    for headers in REFUSED_ON_A_WRITE {
        let response = send(Method::GET, "/api/health/live", headers).await;

        assert_eq!(response.status(), StatusCode::OK, "{headers:?}");
    }
}

#[tokio::test]
async fn no_safe_method_is_refused() {
    for method in [Method::GET, Method::HEAD, Method::OPTIONS] {
        let response = send(
            method.clone(),
            "/api/health/live",
            &[("sec-fetch-site", "cross-site")],
        )
        .await;

        assert_ne!(response.status(), StatusCode::FORBIDDEN, "{method}");
    }
}
