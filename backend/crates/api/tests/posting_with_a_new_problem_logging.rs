//! What posting a **Solution** with a new **Problem** leaves in the logs, through the router and
//! the same subscriber the `backend` binary installs, writing to a buffer.
//!
//! A binary of its own with one test, for the reason `common/logging.rs` gives.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use axum::http::StatusCode;
use sqlx::PgPool;
use time::Duration;

use common::{
    NewProblem, block, capture_logs, check_standalone_as, let_problems_age, let_solutions_age,
    logged_in_member, post_standalone_solution_as, with_problem_by_nobody, with_tags_created,
};

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn no_line_holds_what_either_post_says_and_each_is_logged_as_one_posted_alone(pool: PgPool) {
    // So that the two posted take different numbers.
    with_problem_by_nobody(&pool, NewProblem::titled("Otro")).await;
    let jose = logged_in_member(&pool, "José").await;
    let jose_id = jose.member.id().as_uuid().to_string();
    let repository =
        |path: &str| format!("repository=https%3A%2F%2Fgithub.com%2Fminka-ec%2F{path}");
    let form = |path: &str, title: &str| {
        format!(
            "{}&name=Mapita&description=Camiones&category=otro&tags=Reciclaje\
             &problem_title={title}&problem_description=Oscuridad&problem_place=Guamani",
            repository(path)
        )
    };
    // At `debug`, below production's `info`, with sqlx's lines, which name statements and never
    // what is bound to them.
    let (guard, buffer) = capture_logs("debug");

    for path in ["mapa-basura", "alertas-de-lluvia"] {
        check_standalone_as(&pool, &jose, &repository(path)).await;
    }
    let post = async |body: String| {
        let posted = post_standalone_solution_as(&pool, &jose, &body).await;
        assert_eq!(posted.status, StatusCode::SEE_OTHER);
    };
    // A rule broken, posted, repeated, and each cap in turn.
    post(form("mapa-basura", "")).await;
    post(form("mapa-basura", "Alumbrado")).await;
    post(form("mapa-basura", "Alumbrado")).await;
    post(form("alertas-de-lluvia", "Farolas")).await;
    let_solutions_age(&pool, Duration::minutes(2)).await;
    post(form("alertas-de-lluvia", "Farolas")).await;
    let_problems_age(&pool, Duration::minutes(2)).await;
    // The same Problem as before, then new Tags past the cap, then Blocked.
    post(form("alertas-de-lluvia", "Alumbrado")).await;
    with_tags_created(&pool, &jose, 19, Duration::ZERO).await;
    post(form("alertas-de-lluvia", "Farolas").replace("Reciclaje", "Basural")).await;
    block(&pool, &jose, "spam").await;
    post(form("alertas-de-lluvia", "Farolas")).await;
    drop(guard);

    let logged = buffer.text();
    assert_eq!(
        logged.matches("request finished").count(),
        10,
        "every request is logged: {logged}"
    );
    for part in [
        "minka-ec",
        "mapa-basura",
        "alertas-de-lluvia",
        "apita",
        "Camiones",
        "eciclaje",
        "asural",
        "lumbrado",
        "arolas",
        "scuridad",
        "uamani",
    ] {
        assert!(!logged.contains(part), "{part}: {logged}");
    }
    for message in [
        "a Member posted a Problem",
        "a Member posted a Solution",
        "a Solution was refused by a posting cap",
        "a Problem was refused by a posting cap",
        "a Solution was refused by the cap on new Tags",
        "a Blocked Member's Solution was refused",
    ] {
        let lines: Vec<_> = logged
            .lines()
            .filter(|line| line.contains(message))
            .collect();
        assert_eq!(lines.len(), 1, "{message}: {logged}");
        assert!(lines[0].contains(&jose_id), "{}", lines[0]);
    }
    let problem = buffer.first_line_saying("a Member posted a Problem");
    assert_eq!(problem["number"], 2);
    let solution = buffer.first_line_saying("a Member posted a Solution");
    assert_eq!(solution["number"], 1);
    assert_eq!(solution["problem_number"], 2);
}
