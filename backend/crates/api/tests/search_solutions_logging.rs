//! What a search for **Solutions** leaves in the logs, through the router and the same subscriber
//! the `backend` binary installs, writing to a buffer: that it ran, how many it matched and
//! whether it fell back to similar ones, and never the words searched (spec #333, "Search, in
//! the second pull request").
//!
//! A binary of its own with one test, for the reason `common/logging.rs` gives.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use std::time::Duration;

use axum::body::Body;
use axum::http::{Method, StatusCode};
use sqlx::PgPool;
use sqlx::postgres::PgPoolOptions;

use common::{
    NODE_PEER, NewSolution, Site, TestResponse, capture_logs, from_the_site,
    with_solution_by_nobody,
};

/// Searches `query`, a query string, on the site whose database is `pool`.
async fn search(pool: &PgPool, query: &str) -> TestResponse {
    let request = from_the_site(Method::GET, &format!("/api/v1/solutions/search?{query}"))
        .header("x-request-id", "a-search")
        .body(Body::empty())
        .unwrap();
    Site::new(pool).send_from(NODE_PEER, request).await
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_search_logs_how_many_it_matched_and_whether_it_fell_back_and_never_its_words(
    pool: PgPool,
) {
    let vidrio = NewSolution::named("Vidrio de la plaza")
        .described("Recicla.")
        .at_path("vecindario/vidrio-plaza");
    with_solution_by_nobody(&pool, vidrio).await;
    // A closed port: a search on it fails in the database.
    let unreachable = PgPoolOptions::new()
        .acquire_timeout(Duration::from_millis(500))
        .connect_lazy("postgres://postgres:postgres@127.0.0.1:1/problem_repo")
        .unwrap();
    // At `trace`, below production's `info`, so nothing a search logs at any level, the request
    // span's lines and an extractor's rejection included, holds its words.
    let (guard, buffer) = capture_logs("trace");

    let matched = search(&pool, "q=vidrio+plaza").await;
    let by_path = search(&pool, "q=vecindario%2Fvidrio-plaza").await;
    let similar = search(&pool, "q=bidrio").await;
    let unmatched = search(&pool, "q=xilofonista").await;
    let filler = search(&pool, "q=de+la").await;
    let refused = search(&pool, "q=zanahoria&page=uno").await;
    let failed = search(&unreachable, "q=murcielago").await;
    drop(guard);

    assert_eq!(matched.status, StatusCode::OK);
    assert_eq!(matched.body["total"], 1);
    assert_eq!(by_path.body["total"], 1);
    assert_eq!(similar.body["similar"], true);
    assert_eq!(unmatched.status, StatusCode::OK);
    assert_eq!(filler.status, StatusCode::OK);
    assert_eq!(refused.status, StatusCode::BAD_REQUEST);
    assert_eq!(failed.status, StatusCode::INTERNAL_SERVER_ERROR);
    let logs = buffer.text();
    let lowercased = logs.to_lowercase();
    for word in [
        "vidrio",
        "plaza",
        "vecindario",
        "%2f",
        "bidrio",
        "xilofonista",
        "de+la",
        "de la",
        "zanahoria",
        "uno",
        "murcielago",
        "q=",
    ] {
        assert!(!lowercased.contains(word), "{word:?} in {logs}");
    }
    let searches: Vec<_> = buffer
        .lines_saying("a search for Solutions ran")
        .iter()
        .map(|line| {
            (
                line["matched"].as_i64().unwrap(),
                line["fell_back"].as_bool().unwrap(),
            )
        })
        .collect();
    // Words nothing holds fall back and find nothing similar; filler words never fall back.
    assert_eq!(
        searches,
        [(1, false), (1, false), (0, true), (0, true), (0, false)],
        "{logs}"
    );
    let lines = buffer.lines();
    assert!(
        lines
            .iter()
            .any(|line| line["message"] == "database error" && line["request_id"] == "a-search"),
        "the failure is logged: {logs}"
    );
    assert!(
        lines
            .iter()
            .any(|line| line["message"] == "request finished"
                && line["uri"] == "/api/v1/solutions/search"),
        "the request is logged by its path: {logs}"
    );
}
