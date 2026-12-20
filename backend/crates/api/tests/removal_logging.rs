//! What removing a **Problem** leaves in the logs, through the router and the same subscriber
//! the `backend` binary installs, writing to a buffer.
//!
//! A binary of its own with one test: the subscriber is the test thread's default, and tracing
//! caches per call site whether anything listens, so tests running beside it on other threads
//! without one could hide its lines.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use api::{LogFormat, subscriber};
use axum::http::StatusCode;
use sqlx::PgPool;

use common::{Buffer, NewProblem, logged_in_member, remove_problem_as, with_problem};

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
    let buffer = Buffer::default();
    let writer = buffer.clone();
    // At `debug`, below production's `info`, so nothing a removal logs at any level holds text.
    let guard = tracing::subscriber::set_default(subscriber(LogFormat::Json, "debug", move || {
        writer.clone()
    }));

    let status = remove_problem_as(&pool, &ana, 1).await.status;
    drop(guard);

    assert_eq!(status, StatusCode::SEE_OTHER);
    let logs = buffer.text();
    for text in [TITLE, DESCRIPTION, PLACE, "alumbrado", "Chillogallo"] {
        assert!(!logs.contains(text), "{text:?} in {logs}");
    }
    let removal = buffer
        .lines()
        .into_iter()
        .find(|line| line["message"] == "a Member removed a Problem")
        .unwrap_or_else(|| panic!("the removal is logged: {logs}"));
    assert_eq!(removal["member_id"], ana.member.id().to_string().as_str());
    assert_eq!(removal["number"], 1);
    assert_eq!(removal["images"], 0);
}
