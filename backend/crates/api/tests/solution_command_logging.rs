//! What `backend solution hide` and `backend solution unhide` leave in the logs, through the
//! functions the `backend` binary calls and the same subscriber it installs, writing to a buffer.
//!
//! A binary of its own with one test, as `remove_command_logging.rs` is: the subscriber is the
//! test thread's default, and tracing caches per call site whether anything listens, so tests
//! running beside it on other threads without one could hide its lines.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use api::{
    LogFormat, SolutionToHide, hide_solution_by_number, subscriber, unhide_solution_by_number,
};
use serde_json::json;
use sqlx::PgPool;

use common::Buffer;

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_hide_and_an_unhide_are_logged_with_the_number_and_the_reason_and_never_what_it_is(
    pool: PgPool,
) {
    sqlx::query(
        "INSERT INTO solutions (host, host_repository_id, path, name, description, where_to_use,
                                created_at, updated_at)
         VALUES ('github.com', 1, 'minka-ec/mapa-basura', 'Mapita', 'Camiones de la zona.',
                 'https://uso.example.org', now(), now())",
    )
    .execute(&pool)
    .await
    .unwrap();
    let noted = SolutionToHide::read("1", "spam", Some("Mapita vende rifas")).unwrap();
    let plain = SolutionToHide::read("1", "other", Some("  ")).unwrap();
    let buffer = Buffer::default();
    let writer = buffer.clone();
    // At `debug`, below production's `info`, so nothing the commands log at any level holds text.
    let guard = tracing::subscriber::set_default(subscriber(LogFormat::Json, "debug", move || {
        writer.clone()
    }));

    for solution in [&noted, &plain] {
        hide_solution_by_number(&pool, solution).await.unwrap();
        unhide_solution_by_number(&pool, 1).await.unwrap();
    }
    drop(guard);

    let logs = buffer.text();
    for text in [
        "minka-ec",
        "mapa-basura",
        "Mapita",
        "Camiones",
        "uso.",
        "rifas",
    ] {
        assert!(!logs.contains(text), "{text:?} in {logs}");
    }
    let lines = buffer.lines();
    let logged = |message: &str, fields: [&str; 3]| -> Vec<_> {
        lines
            .iter()
            .filter(|line| line["message"] == message)
            .map(|line| fields.map(|field| line.get(field).cloned()))
            .collect()
    };
    assert_eq!(
        logged("the Solution is Hidden", ["number", "reason", "noted"]),
        [
            [Some(json!(1)), Some(json!("spam")), Some(json!(true))],
            [Some(json!(1)), Some(json!("other")), Some(json!(false))],
        ]
    );
    assert_eq!(
        logged(
            "the Solution is shown again",
            ["number", "hidden_for", "member_id"]
        ),
        [
            [Some(json!(1)), Some(json!("spam")), None],
            [Some(json!(1)), Some(json!("other")), None],
        ]
    );
}
