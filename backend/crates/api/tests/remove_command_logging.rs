//! What `backend problem remove` leaves in the logs, through the function the `backend` binary
//! calls and the same subscriber it installs, writing to a buffer.
//!
//! A binary of its own with one test, as `removal_logging.rs` is: the subscriber is the test
//! thread's default, and tracing caches per call site whether anything listens, so tests
//! running beside it on other threads without one could hide its lines.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use api::{
    LogFormat, MemoryStore, ProblemToRemove, StoreAdapter, remove_problem_by_number, subscriber,
};
use sqlx::PgPool;

use common::{Buffer, logged_in_member};

const TITLE: &str = "Falta alumbrado en el parque";
const DESCRIPTION: &str = "Desde marzo no hay luz.";
const PLACE: &str = "Parque de Chillogallo";

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_maintainers_removal_is_logged_with_the_number_the_reason_and_the_counts_and_never_the_text(
    pool: PgPool,
) {
    let ana = logged_in_member(&pool, "Ana").await;
    sqlx::query(
        "INSERT INTO problems (title, description, place, posted_by) VALUES ($1, $2, $3, $4)",
    )
    .bind(TITLE)
    .bind(DESCRIPTION)
    .bind(PLACE)
    .bind(ana.member.id().as_uuid())
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO votes (problem_id, member_id, cast_at) SELECT id, $1, now() FROM problems",
    )
    .bind(ana.member.id().as_uuid())
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO reports (problem_id, reason, text, received_at)
         SELECT id, 'personal-data', $1, now() FROM problems",
    )
    .bind(format!("Dice «{TITLE}» y da mi nombre"))
    .execute(&pool)
    .await
    .unwrap();
    let problem = ProblemToRemove::read("1", "personal-data").unwrap();
    let buffer = Buffer::default();
    let writer = buffer.clone();
    // At `debug`, below production's `info`, so nothing a removal logs at any level holds text.
    let guard = tracing::subscriber::set_default(subscriber(LogFormat::Json, "debug", move || {
        writer.clone()
    }));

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
    ] {
        assert!(!logs.contains(text), "{text:?} in {logs}");
    }
    let removal = buffer
        .lines()
        .into_iter()
        .find(|line| line["message"] == "a maintainer removed a Problem")
        .unwrap_or_else(|| panic!("the removal is logged: {logs}"));
    assert_eq!(removal["number"], 1);
    assert_eq!(removal["reason"], "personal-data");
    assert_eq!(removal["votes"], 1);
    assert_eq!(removal["reports"], 1);
    assert_eq!(removal["images"], 0);
}
