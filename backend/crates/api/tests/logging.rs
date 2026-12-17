//! The request id and the log lines a request leaves behind, through the axum `Router` and the
//! same subscriber the `backend` binary installs, writing to a buffer instead of stdout.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use std::net::SocketAddr;
use std::time::Duration;

use api::{AppState, LogFormat, router, subscriber};
use axum::body::Body;
use axum::extract::ConnectInfo;
use axum::http::{Request, StatusCode};
use serde_json::{Map, Value};
use sqlx::postgres::PgPoolOptions;
use tower::ServiceExt;

use common::Buffer;

/// Node's address as Rust sees it in the production container.
const NODE_PEER: ([u8; 4], u16) = ([127, 0, 0, 1], 41234);

/// Sends `request` through the router, as if from Node on loopback, while `format` logs at
/// `directives` into a buffer.
async fn send(
    format: LogFormat,
    directives: &str,
    request: Request<Body>,
) -> (axum::response::Response, Buffer) {
    send_from(SocketAddr::from(NODE_PEER), format, directives, request).await
}

/// As `send`, with `peer` as the socket peer.
async fn send_from(
    peer: SocketAddr,
    format: LogFormat,
    directives: &str,
    mut request: Request<Body>,
) -> (axum::response::Response, Buffer) {
    // What `backend serve` provides through `into_make_service_with_connect_info`.
    request.extensions_mut().insert(ConnectInfo(peer));
    let buffer = Buffer::default();
    let writer = buffer.clone();
    let _guard =
        tracing::subscriber::set_default(subscriber(format, directives, move || writer.clone()));
    // A closed port: the OpenAPI document never touches the database, and a read of it fails.
    let pool = PgPoolOptions::new()
        .acquire_timeout(Duration::from_millis(500))
        .connect_lazy("postgres://postgres:postgres@127.0.0.1:1/problem_repo")
        .unwrap();
    let response = router(AppState {
        pool,
        version: "dev",
        public_origin: "http://localhost:3000".parse().unwrap(),
        email_sender: api::SenderAdapter::Recording(api::RecordingSender::default()),
        block_list_key: api::BlockListKey::new("not-a-secret").unwrap(),
        image_store: api::StoreAdapter::Memory(api::MemoryStore::default()),
        image_cleaner: api::JpegCleaner::new(),
        repository_hosts: api::HostsAdapter::Sample,
    })
    .oneshot(request)
    .await
    .unwrap();
    (response, buffer)
}

fn request_id(response: &axum::response::Response) -> &str {
    response
        .headers()
        .get("x-request-id")
        .expect("the response carries x-request-id")
        .to_str()
        .unwrap()
}

#[tokio::test]
async fn an_incoming_request_id_is_echoed_and_on_every_log_line() {
    let request = Request::get("/api/v1/openapi.json")
        .header("x-request-id", "from-node-123")
        .body(Body::empty())
        .unwrap();

    let (response, logs) = send(LogFormat::Json, "info", request).await;

    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(request_id(&response), "from-node-123");
    let lines = logs.lines();
    assert!(!lines.is_empty(), "the request is logged");
    for line in &lines {
        assert_eq!(line["request_id"], "from-node-123", "{line:?}");
        assert_eq!(line["service"], "backend", "{line:?}");
        assert!(line["message"].is_string(), "{line:?}");
        assert!(line["timestamp"].is_string(), "{line:?}");
    }
    let finished = lines
        .iter()
        .find(|line| line["message"] == "request finished")
        .expect("a line reports the response");
    assert_eq!(finished["level"], "info");
    assert_eq!(finished["status"], 200);
    assert_eq!(finished["method"], "GET");
    assert_eq!(finished["uri"], "/api/v1/openapi.json");
    assert!(finished["duration_ms"].is_u64());
}

#[tokio::test]
async fn a_request_id_is_generated_when_none_arrives() {
    let request = Request::get("/no-such-path").body(Body::empty()).unwrap();

    let (response, logs) = send(LogFormat::Json, "info", request).await;

    assert_eq!(response.status(), StatusCode::NOT_FOUND);
    let id = request_id(&response).to_owned();
    assert!(!id.is_empty());
    let lines = logs.lines();
    assert!(!lines.is_empty());
    assert!(lines.iter().all(|line| line["request_id"] == id.as_str()));
}

/// The `client_ip` the request log records for a request from `peer` carrying `headers`.
async fn logged_client_ip(peer: &str, headers: &[(&str, &str)]) -> Value {
    let mut request = Request::get("/api/v1/openapi.json");
    for (name, value) in headers {
        request = request.header(*name, *value);
    }
    let peer = SocketAddr::new(peer.parse().unwrap(), NODE_PEER.1);

    let (_, logs) = send_from(
        peer,
        LogFormat::Json,
        "info",
        request.body(Body::empty()).unwrap(),
    )
    .await;

    let lines = logs.lines();
    let client = lines
        .first()
        .expect("the request is logged")
        .get("client_ip")
        .expect("the line names the client")
        .clone();
    for line in &lines {
        assert_eq!(line["client_ip"], client, "{line:?}");
    }
    client
}

#[tokio::test]
async fn the_client_is_cf_connecting_ip_when_the_peer_is_loopback() {
    let client = logged_client_ip("127.0.0.1", &[("cf-connecting-ip", "203.0.113.7")]).await;

    assert_eq!(client, "203.0.113.7");
}

#[tokio::test]
async fn an_ipv6_loopback_peer_is_trusted_too() {
    let client = logged_client_ip("::1", &[("cf-connecting-ip", "203.0.113.7")]).await;

    assert_eq!(client, "203.0.113.7");
}

#[tokio::test]
async fn an_ipv4_mapped_loopback_peer_is_trusted_too() {
    let client = logged_client_ip("::ffff:127.0.0.1", &[("cf-connecting-ip", "203.0.113.7")]).await;

    assert_eq!(client, "203.0.113.7");
}

#[tokio::test]
async fn an_ipv4_mapped_cf_connecting_ip_is_its_ipv4_address() {
    let client = logged_client_ip("127.0.0.1", &[("cf-connecting-ip", "::ffff:203.0.113.7")]).await;

    assert_eq!(client, "203.0.113.7");
}

#[tokio::test]
async fn a_cf_connecting_ip_that_is_not_an_address_is_ignored() {
    let client = logged_client_ip(
        "127.0.0.1",
        &[("cf-connecting-ip", "203.0.113.7, 198.51.100.1")],
    )
    .await;

    assert_eq!(client, "127.0.0.1");
}

#[tokio::test]
async fn a_repeated_cf_connecting_ip_is_ignored() {
    let client = logged_client_ip(
        "127.0.0.1",
        &[
            ("cf-connecting-ip", "203.0.113.7"),
            ("cf-connecting-ip", "198.51.100.1"),
        ],
    )
    .await;

    assert_eq!(client, "127.0.0.1");
}

#[tokio::test]
async fn cf_connecting_ip_is_ignored_when_the_peer_is_not_loopback() {
    let client = logged_client_ip("198.51.100.1", &[("cf-connecting-ip", "203.0.113.7")]).await;

    assert_eq!(client, "198.51.100.1");
}

#[tokio::test]
async fn x_forwarded_for_is_not_read() {
    let client =
        logged_client_ip("127.0.0.1", &[("x-forwarded-for", "10.9.9.9, 203.0.113.7")]).await;

    assert_eq!(client, "127.0.0.1");
}

#[tokio::test]
async fn without_cf_connecting_ip_the_peer_is_the_client() {
    let client = logged_client_ip("127.0.0.1", &[]).await;

    assert_eq!(client, "127.0.0.1");
}

#[tokio::test]
async fn two_ipv6_addresses_in_the_same_64_are_the_same_client() {
    let one = logged_client_ip(
        "127.0.0.1",
        &[("cf-connecting-ip", "2001:db8:1:2:aaaa:bbbb:cccc:dddd")],
    )
    .await;
    let other = logged_client_ip("127.0.0.1", &[("cf-connecting-ip", "2001:db8:1:2::1")]).await;
    let neighbour = logged_client_ip("127.0.0.1", &[("cf-connecting-ip", "2001:db8:1:3::1")]).await;

    assert_eq!(one, "2001:db8:1:2::/64");
    assert_eq!(other, one);
    assert_ne!(neighbour, one);
}

#[tokio::test]
async fn an_ipv6_peer_is_grouped_by_its_64() {
    let client = logged_client_ip("2001:db8:1:2::9", &[]).await;

    assert_eq!(client, "2001:db8:1:2::/64");
}

#[tokio::test]
async fn health_probes_are_logged_only_at_debug() {
    let probe = || {
        Request::get("/api/health/live")
            .body(Body::empty())
            .unwrap()
    };

    let (_, at_info) = send(LogFormat::Json, "info", probe()).await;
    let (_, at_debug) = send(LogFormat::Json, "debug", probe()).await;

    assert_eq!(at_info.text(), "");
    assert!(
        at_debug
            .lines()
            .iter()
            .any(|line| line["message"] == "request finished")
    );
}

/// A query string no line may hold: a search puts the words searched in one, so every route's
/// request log records the path alone (spec #268, "Limits and logs").
const QUERY: &str = "palabras=alumbrado+del+parque";

/// The lines a request to `path?QUERY` leaves at `directives`, after checking that none holds the
/// query string, or any part of it, and that every line holds the path and the request id.
async fn logged_without_the_query(
    path: &str,
    directives: &str,
) -> (StatusCode, Vec<Map<String, Value>>) {
    let request = Request::get(format!("{path}?{QUERY}"))
        .header("x-request-id", "from-node-123")
        .body(Body::empty())
        .unwrap();

    let (response, logs) = send(LogFormat::Json, directives, request).await;

    let text = logs.text();
    for part in [QUERY, "palabras", "alumbrado", "?"] {
        assert!(!text.contains(part), "{part:?} in {text}");
    }
    let lines = logs.lines();
    assert!(!lines.is_empty(), "the request is logged");
    for line in &lines {
        assert_eq!(line["uri"], path, "{line:?}");
        assert_eq!(line["request_id"], "from-node-123", "{line:?}");
        assert_eq!(line["method"], "GET", "{line:?}");
    }
    (response.status(), lines)
}

#[tokio::test]
async fn a_request_that_succeeds_logs_its_path_and_never_its_query_string() {
    // At production's `info`; the other requests log at `debug`, which holds every line.
    let (status, lines) = logged_without_the_query("/api/v1/openapi.json", "info").await;

    assert_eq!(status, StatusCode::OK);
    assert!(
        lines
            .iter()
            .any(|line| line["message"] == "request finished" && line["status"] == 200)
    );
}

#[tokio::test]
async fn a_request_that_fails_logs_its_path_and_never_its_query_string() {
    // The helper's pool points at a closed port, so listing Problems fails in the database.
    let (status, lines) = logged_without_the_query("/api/v1/problems", "debug").await;

    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
    assert!(lines.iter().any(|line| line["message"] == "database error"));
    assert!(
        lines
            .iter()
            .any(|line| line["message"] == "request finished" && line["status"] == 500)
    );
}

#[tokio::test]
async fn a_request_to_no_route_logs_its_path_and_never_its_query_string() {
    let (status, _) = logged_without_the_query("/no-such-path", "debug").await;

    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn a_health_probe_logs_its_path_and_never_its_query_string() {
    let (status, lines) = logged_without_the_query("/api/health/live", "debug").await;

    assert_eq!(status, StatusCode::OK);
    let finished = lines
        .iter()
        .find(|line| line["message"] == "request finished")
        .expect("a probe is logged at debug");
    assert_eq!(finished["status"], 200);
}

#[tokio::test]
async fn the_request_log_keeps_its_target_for_rust_log_directives() {
    let request = Request::get("/api/v1/openapi.json")
        .body(Body::empty())
        .unwrap();

    let (_, logs) = send(LogFormat::Json, "warn,api::telemetry=info", request).await;

    let lines = logs.lines();
    let finished = lines
        .iter()
        .find(|line| line["message"] == "request finished")
        .expect("`api::telemetry=info` enables the request log");
    assert_eq!(finished["target"], "api::telemetry");
}

#[tokio::test]
async fn the_database_error_log_keeps_its_target_for_rust_log_directives() {
    // The helper's pool points at a closed port, so listing Problems fails in the database.
    let request = Request::get("/api/v1/problems")
        .body(Body::empty())
        .unwrap();

    let (response, logs) = send(LogFormat::Json, "off,api::error=error", request).await;

    assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
    let lines = logs.lines();
    let error = lines
        .iter()
        .find(|line| line["message"] == "database error")
        .expect("`api::error=error` enables the database error log");
    assert_eq!(error["target"], "api::error");
}

#[tokio::test]
async fn pretty_output_is_human_readable_text_with_the_request_id() {
    let request = Request::get("/api/v1/openapi.json")
        .header("x-request-id", "from-node-123")
        .body(Body::empty())
        .unwrap();

    let (_, logs) = send(LogFormat::Pretty, "info", request).await;

    let text = logs.text();
    assert!(text.contains("request finished"), "{text}");
    assert!(text.contains("from-node-123"), "{text}");
    assert!(serde_json::from_str::<Value>(text.lines().next().unwrap()).is_err());
}

#[test]
fn log_format_is_json_or_pretty() {
    assert_eq!("json".parse::<LogFormat>().unwrap(), LogFormat::Json);
    assert_eq!("pretty".parse::<LogFormat>().unwrap(), LogFormat::Pretty);
    assert!("yaml".parse::<LogFormat>().is_err());
}
