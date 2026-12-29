//! What removing a **Problem** leaves in the logs, through the router and the same subscriber
//! the `backend` binary installs, writing to a buffer.
//!
//! A binary of its own with one test, for the reason `common/logging.rs` gives.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use axum::http::StatusCode;
use sqlx::PgPool;

use common::{
    NewProblem, PROBLEM, capture_logs, logged_in_member, remove_problem_as, with_comment,
    with_problem,
};

const TITLE: &str = "Falta alumbrado en el parque";
const DESCRIPTION: &str = "Desde marzo no hay luz.";
const PLACE: &str = "Parque de Chillogallo";

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_removal_is_logged_with_the_member_and_the_number_and_never_the_text(pool: PgPool) {
    let ana = logged_in_member(&pool, "Ana").await;
    let problem = NewProblem::titled(TITLE)
        .described(DESCRIPTION)
        .at_place(PLACE);
    with_problem(&pool, &ana, problem).await;
    with_comment(&pool, &ana, PROBLEM, "Llamen a don Luis").await;
    // At `debug`, below production's `info`, so nothing a removal logs at any level holds text.
    let (guard, buffer) = capture_logs("debug");

    let status = remove_problem_as(&pool, &ana, 1).await.status;
    drop(guard);

    assert_eq!(status, StatusCode::SEE_OTHER);
    let logs = buffer.text();
    for text in [
        TITLE,
        DESCRIPTION,
        PLACE,
        "alumbrado",
        "Chillogallo",
        "Luis",
    ] {
        assert!(!logs.contains(text), "{text:?} in {logs}");
    }
    let removal = buffer.first_line_saying("a Member removed a Problem");
    assert_eq!(removal["member_id"], ana.member.id().to_string().as_str());
    assert_eq!(removal["number"], 1);
    assert_eq!(removal["comments"], 1);
    assert_eq!(removal["images"], 0);
}
