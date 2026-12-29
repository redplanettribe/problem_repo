//! What `backend problem remove` leaves in the logs, through the function the `backend` binary
//! calls and the same subscriber it installs, writing to a buffer.
//!
//! A binary of its own with one test, for the reason `common/logging.rs` gives.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use api::{MemoryStore, ProblemToRemove, StoreAdapter, remove_problem_by_number};
use domain::problems::PostNumber;
use sqlx::PgPool;

use common::{
    NewProblem, NewReport, capture_logs, logged_in_member, with_comment, with_problem, with_report,
    with_vote,
};

const TITLE: &str = "Falta alumbrado en el parque";
const DESCRIPTION: &str = "Desde marzo no hay luz.";
const PLACE: &str = "Parque de Chillogallo";

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_maintainers_removal_is_logged_with_the_number_the_reason_and_the_counts_and_never_the_text(
    pool: PgPool,
) {
    let ana = logged_in_member(&pool, "Ana").await;
    let problem = NewProblem::titled(TITLE)
        .described(DESCRIPTION)
        .at_place(PLACE);
    let number = with_problem(&pool, &ana, problem).await;
    with_vote(&pool, &ana, number).await;
    let quoting = format!("Dice «{TITLE}» y da mi nombre");
    let report = NewReport::for_reason("personal-data").saying(&quoting);
    with_report(&pool, PostNumber::problem(number), report).await;
    with_comment(
        &pool,
        &ana,
        PostNumber::problem(number),
        "Llamen a don Luis",
    )
    .await;
    let problem = ProblemToRemove::read("1", "personal-data").unwrap();
    // At `debug`, below production's `info`, so nothing a removal logs at any level holds text.
    let (guard, buffer) = capture_logs("debug");

    let removed = remove_problem_by_number(
        &pool,
        &StoreAdapter::Memory(MemoryStore::default()),
        &problem,
    )
    .await;
    drop(guard);

    removed.unwrap();
    let logs = buffer.text();
    for text in [
        TITLE,
        DESCRIPTION,
        PLACE,
        "alumbrado",
        "Chillogallo",
        "nombre",
        "Luis",
    ] {
        assert!(!logs.contains(text), "{text:?} in {logs}");
    }
    let removal = buffer.first_line_saying("a maintainer removed a Problem");
    assert_eq!(removal["number"], 1);
    assert_eq!(removal["reason"], "personal-data");
    assert_eq!(removal["comments"], 1);
    assert_eq!(removal["votes"], 1);
    assert_eq!(removal["reports"], 1);
    assert_eq!(removal["images"], 0);
}
