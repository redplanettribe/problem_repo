//! What posting a **Solution** that starts from its **Repository** leaves in the logs, at both steps
//! and in the two reads between them, through the router and the same subscriber the `backend`
//! binary installs, writing to a buffer.
//!
//! A binary of its own with one test, for the reason `common/logging.rs` gives.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use axum::http::StatusCode;
use sqlx::PgPool;
use time::Duration;

use common::{
    NewProblem, block, capture_logs, check_standalone_as, logged_in_member,
    post_standalone_solution_as, read_as, standalone_proposal_as, with_checks,
    with_problem_by_nobody,
};

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn no_line_holds_the_repository_or_the_text_and_a_post_or_a_refusal_names_the_member(
    pool: PgPool,
) {
    let problem = NewProblem::titled("Falta alumbrado en el parque").described("Desde marzo.");
    with_problem_by_nobody(&pool, problem).await;
    let jose = logged_in_member(&pool, "José").await;
    let jose_id = jose.member.id().as_uuid().to_string();
    let address = |path: &str| format!("repository=https%3A%2F%2Fgithub.com%2Fminka-ec%2F{path}");
    let form = format!(
        "{}&name=Mapita&description=Camiones&where_to_use=uso.example.org&category=otro",
        address("mapa-basura")
    );
    // At `debug`, below production's `info`, with sqlx's lines, which name statements and never
    // what is bound to them.
    let (guard, buffer) = capture_logs("debug");

    for path in ["mapa-basura", "no-existe", "sin-respuesta"] {
        let checked = check_standalone_as(&pool, &jose, &address(path)).await;
        assert_eq!(checked.status, StatusCode::SEE_OTHER);
    }
    let mapa = "https://github.com/minka-ec/mapa-basura";
    let shown = standalone_proposal_as(&pool, &jose, mapa).await;
    assert_eq!(shown.status, StatusCode::OK);
    let state = read_as(&pool, "/api/v1/solutions/posting", Some(&jose)).await;
    assert_eq!(state.status, StatusCode::OK);
    // With no Problem, for one that never was, posted, and another within the minute.
    let another = address("alertas-de-lluvia");
    check_standalone_as(&pool, &jose, &another).await;
    for body in [
        form.clone(),
        format!("{form}&problem=9"),
        format!("{form}&problem=1"),
        format!("{another}&name=Mapita&description=Camiones&category=otro&problem=1"),
    ] {
        let posted = post_standalone_solution_as(&pool, &jose, &body).await;
        assert_eq!(posted.status, StatusCode::SEE_OTHER);
    }
    // Already a Solution, then no check left, then Blocked at both steps.
    check_standalone_as(&pool, &jose, &address("mapa-basura")).await;
    with_checks(&pool, &jose, 15, Duration::ZERO).await;
    check_standalone_as(&pool, &jose, &another).await;
    block(&pool, &jose, "spam").await;
    check_standalone_as(&pool, &jose, &another).await;
    post_standalone_solution_as(&pool, &jose, &form).await;
    drop(guard);

    let logged = buffer.text();
    assert_eq!(
        logged.matches("request finished").count(),
        14,
        "every request is logged: {logged}"
    );
    for part in [
        "minka-ec",
        "mapa-basura",
        "no-existe",
        "sin-respuesta",
        "alertas-de-lluvia",
        "Mapita",
        "mapita",
        "Camiones",
        "uso.",
    ] {
        assert!(!logged.contains(part), "{part}: {logged}");
    }
    for message in [
        "a Member posted a Solution",
        "a Solution was refused by a posting cap",
        "a check of a Repository was refused by its cap",
        "a Blocked Member's check of a Repository was refused",
        "a Blocked Member's Solution was refused",
    ] {
        let lines: Vec<_> = logged
            .lines()
            .filter(|line| line.contains(message))
            .collect();
        assert_eq!(lines.len(), 1, "{message}: {logged}");
        assert!(lines[0].contains(&jose_id), "{}", lines[0]);
    }
    let posted = buffer.first_line_saying("a Member posted a Solution");
    assert_eq!(posted["number"], 1);
    assert_eq!(posted["problem_number"], 1);
}
