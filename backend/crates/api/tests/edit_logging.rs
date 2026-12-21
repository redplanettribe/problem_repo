//! What editing a **Problem** leaves in the logs, through the router and the same subscriber
//! the `backend` binary installs, writing to a buffer: never its text, **Categories** or
//! **Tags**.
//!
//! A binary of its own with one test, for the reason `common/logging.rs` gives.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use axum::http::{StatusCode, header};
use sqlx::PgPool;

use common::{NewProblem, capture_logs, edit_problem_as, logged_in_member, with_problem};

const TITLE: &str = "Falta alumbrado en el parque";
const DESCRIPTION: &str = "Desde marzo no hay luz.";
const PLACE: &str = "Parque de Chillogallo";

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn an_edit_is_logged_with_the_member_and_the_number_and_never_the_text_before_or_after(
    pool: PgPool,
) {
    let ana = logged_in_member(&pool, "Ana").await;
    let problem = NewProblem::titled(TITLE)
        .described(DESCRIPTION)
        .at_place(PLACE);
    with_problem(&pool, &ana, problem).await;
    // At `debug`, below production's `info`, so nothing an edit logs at any level holds text.
    let (guard, buffer) = capture_logs("debug");

    let status = edit_problem_as(
        &pool,
        &ana,
        1,
        "title=Baches+en+la+calle+Larga&description=Hay+baches+grandes.&place=Quito+Sur\
         &category=medio-ambiente&category=tramites&tags=Ciclov%C3%ADa+Norte%2C+Floresta",
    )
    .await
    .status;
    let refused = edit_problem_as(
        &pool,
        &ana,
        1,
        "title=Baches&description=Hay+baches.&category=tramites\
         &tags=Rinc%C3%B3n+Sur%2C+%23Mariscal",
    )
    .await;
    drop(guard);

    assert_eq!(status, StatusCode::SEE_OTHER);
    assert!(
        refused
            .header(header::LOCATION)
            .ends_with("/editar?error=etiqueta-forma&etiqueta=%23Mariscal"),
        "{}",
        refused.header(header::LOCATION)
    );
    let logs = buffer.text();
    for text in [
        TITLE,
        DESCRIPTION,
        PLACE,
        "alumbrado",
        "Chillogallo",
        "Baches",
        "baches",
        "Quito Sur",
        "medio-ambiente",
        "Medio ambiente",
        "tramites",
        "Trámites",
        "Ciclov",
        "ciclov",
        "Floresta",
        "floresta",
        "Rinc",
        "rinc",
        "Mariscal",
        "mariscal",
    ] {
        assert!(!logs.contains(text), "{text:?} in {logs}");
    }
    let edit = buffer.first_line_saying("a Member edited a Problem");
    assert_eq!(edit["member_id"], ana.member.id().to_string().as_str());
    assert_eq!(edit["number"], 1);
}
