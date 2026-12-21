//! What deleting an **Image** leaves in the logs when the store fails to delete its objects,
//! through the router and the same subscriber the `backend` binary installs, writing to a
//! buffer: the deletion stands and is logged with the Member, the number and the key, and
//! each object left for the hourly cleanup is logged with its key.
//!
//! A binary of its own with one test, for the reason `common/logging.rs` gives.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use axum::http::{Method, StatusCode};
use domain::problems::PostNumber;
use sqlx::PgPool;

use common::{
    NewImage, NewProblem, Site, capture_logs, logged_in_member, send, with_image, with_problem,
};

/// The key of the **Image** the test deletes.
const KEY: &str = "0123456789abcdef0123456789abcdef";

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_deletion_is_logged_and_so_is_each_object_a_failing_store_left(pool: PgPool) {
    let ana = logged_in_member(&pool, "Ana").await;
    let problem =
        NewProblem::titled("Falta alumbrado en el parque").described("Desde marzo no hay luz.");
    let number = with_problem(&pool, &ana, problem).await;
    let site = Site::new(&pool);
    with_image(
        &site,
        &ana,
        PostNumber::problem(number),
        NewImage::keyed(KEY),
    )
    .await;
    site.images.fail();
    let (guard, buffer) = capture_logs("info");

    let response = send(
        &site,
        Method::POST,
        &format!("/api/v1/problems/1/images/{KEY}/delete"),
        Some(&ana.cookie),
    )
    .await;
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
    let deleted = buffer.first_line_saying("a Member deleted an Image");
    assert_eq!(deleted["member_id"], ana.member.id().to_string().as_str());
    assert_eq!(deleted["number"], 1);
    assert_eq!(deleted["key"], KEY);
    assert_eq!(deleted["level"], "info");
}
