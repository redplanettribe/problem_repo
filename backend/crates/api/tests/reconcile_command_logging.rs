//! What `backend image reconcile` leaves in the logs, through the function the `backend` binary
//! calls and the same subscriber it installs, writing to a buffer: how many rows it dropped,
//! and nothing of which they were nor whose.
//!
//! A binary of its own with one test, for the reason `common/logging.rs` gives.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use api::{StoreAdapter, reconcile_images};
use domain::problems::PostNumber;
use sqlx::PgPool;

use common::{
    NewImage, NewProblem, NewSolution, Site, capture_logs, logged_in_member,
    with_avatar_the_store_lacks, with_image_the_store_lacks, with_object, with_problem,
    with_solution,
};

const TITLE: &str = "Falta alumbrado en el parque";
const IMAGE_KEY: &str = "0123456789abcdef0123456789abcdef";
const SOLUTION_IMAGE_KEYS: [&str; 2] = [
    "11111111111111111111111111111111",
    "22222222222222222222222222222222",
];
const PATH: &str = "minka-ec/mapa-basura";
const NAME: &str = "Mapa de la basura";
const AVATAR_KEY: &str = "fedcba9876543210fedcba9876543210";

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_command_logs_how_many_rows_it_dropped_and_nothing_of_whose(pool: PgPool) {
    let ana = logged_in_member(&pool, "Ana").await;
    let problem = NewProblem::titled(TITLE).described("Desde marzo no hay luz.");
    with_problem(&pool, &ana, problem).await;
    with_image_the_store_lacks(&pool, PostNumber::problem(1), NewImage::keyed(IMAGE_KEY)).await;
    let solution = NewSolution::named(NAME).described("Así.").at_path(PATH);
    with_solution(&pool, &ana, solution, 1).await;
    for key in SOLUTION_IMAGE_KEYS {
        with_image_the_store_lacks(&pool, PostNumber::solution(1), NewImage::keyed(key)).await;
    }
    with_avatar_the_store_lacks(&pool, &ana, AVATAR_KEY).await;
    // One object of no row's, so the store is not empty and every row is dropped.
    let site = Site::new(&pool);
    with_object(&site, "avatars/00000000000000000000000000000000.jpg").await;
    let store = StoreAdapter::Memory(site.images.clone());
    // At `debug`, below production's `info`, so nothing the command logs at any level names
    // what it dropped.
    let (guard, buffer) = capture_logs("debug");

    let reconciled = reconcile_images(&pool, &store).await;
    drop(guard);

    reconciled.unwrap();
    let logs = buffer.text();
    for text in [
        TITLE,
        "Ana",
        "\"ana\"",
        PATH,
        NAME,
        IMAGE_KEY,
        SOLUTION_IMAGE_KEYS[0],
        SOLUTION_IMAGE_KEYS[1],
        AVATAR_KEY,
        &ana.member.id().to_string(),
    ] {
        assert!(!logs.contains(text), "{text:?} in {logs}");
    }
    let line = buffer.first_line_saying("the rows whose picture is missing are dropped");
    assert_eq!(line["level"], "info");
    assert_eq!(line["images_dropped"], 3);
    assert_eq!(line["images_of_problems"], 1);
    assert_eq!(line["images_of_solutions"], 2);
    assert_eq!(line["avatars_cleared"], 1);
}
