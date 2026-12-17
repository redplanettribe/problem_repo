//! What the site's sitemap lists from the **Solutions**, on a freshly migrated Postgres per test.
//! That a **Hidden** one leaves it is in `hiding_solutions.rs`, and what an edit does to it in
//! `editing_solutions.rs`.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use axum::http::{Method, StatusCode};
use serde_json::json;
use sqlx::PgPool;

use common::send;

const SITEMAP: &str = "/api/v1/solutions/sitemap";

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn with_no_solutions_the_sitemap_read_lists_none(pool: PgPool) {
    let response = send(&pool, Method::GET, SITEMAP, None).await;

    assert_eq!(response.status, StatusCode::OK);
    assert_eq!(response.body, json!({ "solutions": [], "categories": [] }));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_sitemap_read_has_every_solutions_number_slug_and_last_change_in_order_of_number(
    pool: PgPool,
) {
    // Inserted out of order, and more than a page of any list, so neither the order of insertion
    // nor paging can pass for the order of number. None addresses a Problem, which takes no
    // Solution out.
    sqlx::query(
        "INSERT INTO solutions (number, host, host_repository_id, path, name, description,
                                created_at, updated_at)
         VALUES (3, 'github.com', 3, 'minka-ec/agua', 'Niños con agua, ya', 'Así.',
                 '2026-12-02 08:30:00-05', '2026-12-03 09:00:00.5-05'),
                (1, 'github.com', 1, 'minka-ec/mapa', '¿¿??', 'Así.',
                 '2026-12-01Z', '2026-12-01Z')",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO solutions (number, host, host_repository_id, path, name, description,
                                created_at, updated_at)
         SELECT n, 'github.com', n, 'minka-ec/r' || n, 'Solution ' || n, 'Así.', now(), now()
         FROM generate_series(4, 103) AS n",
    )
    .execute(&pool)
    .await
    .unwrap();

    let response = send(&pool, Method::GET, SITEMAP, None).await;

    assert_eq!(response.status, StatusCode::OK);
    let entries = response.body["solutions"].as_array().unwrap();
    assert_eq!(
        entries[..2],
        [
            json!({ "number": 1, "slug": "", "updatedAt": "2026-12-01T00:00:00Z" }),
            json!({
                "number": 3,
                "slug": "ninos-con-agua-ya",
                "updatedAt": "2026-12-03T14:00:00.5Z",
            }),
        ]
    );
    let numbers: Vec<i64> = entries
        .iter()
        .map(|entry| entry["number"].as_i64().unwrap())
        .collect();
    let in_order: Vec<i64> = [1, 3].into_iter().chain(4..=103).collect();
    assert_eq!(numbers, in_order);
}
