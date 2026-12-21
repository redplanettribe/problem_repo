//! What fetching an **Image** whose object the store lacks leaves in the logs, through the
//! router and the same subscriber the `backend` binary installs, writing to a buffer.
//!
//! A binary of its own with one test, for the reason `common/logging.rs` gives.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use axum::http::StatusCode;
use domain::problems::PostNumber;
use sqlx::PgPool;

use common::{
    NewImage, NewProblem, capture_logs, read, with_image_the_store_lacks, with_problem_by_nobody,
};

/// The key of the **Image** whose objects the store never received.
const KEY: &str = "0123456789abcdef0123456789abcdef";

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn an_image_the_store_lacks_is_logged_with_its_key(pool: PgPool) {
    // A row whose objects are gone, as after a database restored from before they were deleted.
    let problem =
        NewProblem::titled("Falta alumbrado en el parque").described("Desde marzo no hay luz.");
    let number = with_problem_by_nobody(&pool, problem).await;
    with_image_the_store_lacks(&pool, PostNumber::problem(number), NewImage::keyed(KEY)).await;
    let (guard, buffer) = capture_logs("info");

    let response = read(&pool, &format!("/api/v1/images/{KEY}/1600.jpg"), None).await;
    drop(guard);

    assert_eq!(response.status, StatusCode::SERVICE_UNAVAILABLE);
    let logs = buffer.text();
    let lacked = buffer.lines_saying("the store lacks a picture its row names");
    assert_eq!(lacked.len(), 1, "{logs}");
    assert_eq!(lacked[0]["key"], KEY);
    assert_eq!(lacked[0]["object"], format!("images/{KEY}/1600.jpg"));
    assert_eq!(lacked[0]["level"], "error");
}
