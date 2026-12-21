//! What `backend solution remove`, `removals`, `reapply-removals` and `stop-addressing` leave in
//! the logs, through the functions the `backend` binary calls and the same subscriber it
//! installs, writing to a buffer.
//!
//! A binary of its own with one test, as `solution_command_logging.rs` is: the subscriber is the
//! test thread's default, and tracing caches per call site whether anything listens, so tests
//! running beside it on other threads without one could hide its lines.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use api::{
    AddressingToStop, LogFormat, SolutionToRemove, list_solution_removals,
    reapply_solution_removals, remove_solution_by_number, solution_removals_since, stop_addressing,
    subscriber,
};
use domain::problems::PostNumber;
use serde_json::{Map, Value, json};
use sqlx::PgPool;
use time::OffsetDateTime;

use common::{
    Buffer, NewProblem, NewReport, NewSolution, logged_in_member, said, with_problems, with_report,
    with_solutions,
};

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn each_command_logs_numbers_and_counts_and_never_what_the_solution_is_or_who_said_it(
    pool: PgPool,
) {
    let ana = logged_in_member(&pool, "Ana").await;
    let id = ana.member.id().as_uuid();
    let problem = NewProblem::titled("Falta alumbrado").described("Desde marzo.");
    with_problems(&pool, &ana, 2, &problem).await;
    let mapita = NewSolution::named("Mapita")
        .described("Camiones de la zona.")
        .at_path("minka-ec/mapa-basura")
        .used_at("https://uso.example.org");
    for solution in with_solutions(&pool, &ana, 2, &mapita, 1).await {
        said(&pool, &ana, solution, 2, OffsetDateTime::now_utc()).await;
        let report = NewReport::for_reason("spam").saying("Mapita vende rifas");
        with_report(&pool, PostNumber::solution(solution), report).await;
    }
    let buffer = Buffer::default();
    let writer = buffer.clone();
    // At `debug`, below production's `info`, so nothing the commands log at any level holds text.
    let guard = tracing::subscriber::set_default(subscriber(LogFormat::Json, "debug", move || {
        writer.clone()
    }));

    let addressing = AddressingToStop::read("1", "2").unwrap();
    stop_addressing(&pool, &addressing).await.unwrap();
    let solution = SolutionToRemove::read("1", "personal-data").unwrap();
    remove_solution_by_number(&pool, &common::empty_store(), &solution)
        .await
        .unwrap();
    let since = solution_removals_since("2000-01-01").unwrap();
    let list = list_solution_removals(&pool, since).await.unwrap();
    let both = format!("{list}solution 2 2026-12-02T11:30:00Z\n");
    reapply_solution_removals(&pool, &both).await.unwrap();
    drop(guard);

    let logs = buffer.text();
    let id = id.to_string();
    for text in [
        "minka-ec",
        "basura",
        "Mapita",
        "Camiones",
        "uso.",
        "rifas",
        "alumbrado",
        "marzo",
        &id,
    ] {
        assert!(!logs.contains(text), "{text:?} in {logs}");
    }
    let logged: Vec<_> = buffer
        .lines()
        .into_iter()
        .filter(|line| line["level"] == "info")
        .map(without_when_and_where)
        .collect();
    assert_eq!(
        logged,
        [
            json!({
                "message": "the Solution no longer addresses the Problem",
                "number": 1,
                "problem": 2,
            }),
            json!({
                "message": "a maintainer removed a Solution",
                "number": 1,
                "reason": "personal-data",
                "statements": 1,
                "reports": 1,
                "images": 0,
            }),
            json!({
                "message": "the removals of Solutions are applied again",
                "listed": 2,
                "removed_again": 1,
            }),
        ]
    );
}

/// The message and the fields of a log line.
fn without_when_and_where(mut line: Map<String, Value>) -> Value {
    for key in ["timestamp", "level", "target", "service"] {
        line.remove(key);
    }
    Value::Object(line)
}
