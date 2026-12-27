//! What the `hide` and `unhide` commands of either kind of **Post** leave in the logs, through the
//! functions the `backend` binary calls and the same subscriber it installs, writing to a buffer.
//!
//! A binary of its own with one test, for the reason `common/logging.rs` gives.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use api::{PostToHide, hide_post_by_number, unhide_post_by_number};
use domain::problems::{PostKind, PostNumber};
use serde_json::json;
use sqlx::PgPool;

use common::{
    NewProblem, NewSolution, capture_logs, with_problem_by_nobody, with_solution_by_nobody,
};

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_hide_and_an_unhide_are_logged_with_the_number_and_the_reason_and_never_what_it_is(
    pool: PgPool,
) {
    let baches = NewProblem::titled("Baches en la avenida")
        .described("Nadie los tapa.")
        .at_place("Quitumbe");
    with_problem_by_nobody(&pool, baches).await;
    let mapita = NewSolution::named("Mapita")
        .described("Camiones de la zona.")
        .at_path("minka-ec/mapa-basura")
        .used_at("https://uso.example.org");
    with_solution_by_nobody(&pool, mapita).await;
    let hides = |kind, quote| {
        [("spam", Some(quote)), ("other", Some("  ")), ("spam", None)]
            .map(|(reason, note)| PostToHide::read(kind, "1", reason, note).unwrap())
    };
    let of_the_problem = hides(PostKind::Problem, "Baches vende rifas");
    let of_the_solution = hides(PostKind::Solution, "Mapita vende rifas");
    // At `debug`, below production's `info`, so nothing the commands log at any level holds text.
    let (guard, buffer) = capture_logs("debug");

    for (post, hides) in [
        (PostNumber::problem(1), &of_the_problem),
        (PostNumber::solution(1), &of_the_solution),
    ] {
        for to_hide in hides {
            hide_post_by_number(&pool, to_hide).await.unwrap();
            unhide_post_by_number(&pool, post).await.unwrap();
        }
    }
    drop(guard);

    let logs = buffer.text();
    for text in [
        "Baches",
        "Nadie",
        "Quitumbe",
        "minka-ec",
        "mapa-basura",
        "Mapita",
        "Camiones",
        "uso.",
        "rifas",
    ] {
        assert!(!logs.contains(text), "{text:?} in {logs}");
    }
    let logged = |message: &str, fields: [&str; 4]| -> Vec<_> {
        buffer
            .lines_saying(message)
            .iter()
            .map(|line| fields.map(|field| line.get(field).cloned()))
            .collect()
    };
    for (hidden, shown_again) in [
        ("the Problem is Hidden", "the Problem is shown again"),
        ("the Solution is Hidden", "the Solution is shown again"),
    ] {
        let info = Some(json!("INFO"));
        let number = Some(json!(1));
        assert_eq!(
            logged(hidden, ["level", "number", "reason", "noted"]),
            [("spam", true), ("other", false), ("spam", false)].map(|(reason, noted)| [
                info.clone(),
                number.clone(),
                Some(json!(reason)),
                Some(json!(noted))
            ])
        );
        assert_eq!(
            logged(shown_again, ["level", "number", "hidden_for", "member_id"]),
            ["spam", "other", "spam"].map(|reason| [
                info.clone(),
                number.clone(),
                Some(json!(reason)),
                None
            ])
        );
    }
}
