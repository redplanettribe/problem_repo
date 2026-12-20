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
use serde_json::{Map, Value, json};
use sqlx::PgPool;

use common::{Buffer, NewProblem, logged_in_member, with_problems};

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn each_command_logs_numbers_and_counts_and_never_what_the_solution_is_or_who_said_it(
    pool: PgPool,
) {
    let ana = logged_in_member(&pool, "Ana").await;
    let id = ana.member.id().as_uuid();
    let problem = NewProblem::titled("Falta alumbrado").described("Desde marzo.");
    with_problems(&pool, &ana, 2, &problem).await;
    for statement in [
        "INSERT INTO solutions (host, host_repository_id, path, name, description, where_to_use,
                                posted_by, created_at, updated_at)
         SELECT 'github.com', n, 'minka-ec/mapa-basura', 'Mapita', 'Camiones de la zona.',
                'https://uso.example.org', $1, now(), now()
         FROM generate_series(1, 2) AS n",
        "INSERT INTO solution_addresses_problem (solution_id, problem_id, said_by, said_at)
         SELECT solutions.id, problems.id, $1, now() FROM solutions, problems",
    ] {
        sqlx::query(statement)
            .bind(id)
            .execute(&pool)
            .await
            .unwrap();
    }
    sqlx::query(
        "INSERT INTO reports (solution_id, reason, text, received_at)
         SELECT id, 'spam', 'Mapita vende rifas', now() FROM solutions",
    )
    .execute(&pool)
    .await
    .unwrap();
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
