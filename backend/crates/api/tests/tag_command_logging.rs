//! What `backend tag refuse`, `backend tag allow` and `backend tag merge` leave in the logs,
//! through the functions the `backend` binary calls and the same subscriber it installs,
//! writing to a buffer. Unlike every other line about a **Tag**, these name it: a maintainer
//! typed it (spec #311). Each counts the **Problems** and the **Solutions** it acted on, since
//! the Tags are one pool for both (spec #402).
//!
//! A binary of its own with one test, for the reason `common/logging.rs` gives.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use api::{TagToMerge, allow_tag_by_name, merge_tag_by_name, refuse_tag_by_name, tag_given};
use sqlx::PgPool;

use common::{NewSolution, capture_logs, logged_in_member, post_problem_as, with_solution};

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn each_command_logs_the_tag_it_was_given_and_how_many_problems_and_solutions_it_touched(
    pool: PgPool,
) {
    let ana = logged_in_member(&pool, "Ana").await;
    post_problem_as(
        &pool,
        &ana,
        "title=Falta+alumbrado&description=Desde+marzo.&category=seguridad\
         &tags=basuras%2C+groseria",
    )
    .await;
    let solution = NewSolution::named("Mapa de calles").tagged(&["basuras", "Grosería"]);
    with_solution(&pool, &ana, solution, 1).await;
    let (guard, buffer) = capture_logs("info");

    refuse_tag_by_name(&pool, &tag_given("Grosería").unwrap())
        .await
        .unwrap();
    allow_tag_by_name(&pool, &tag_given("groseria").unwrap())
        .await
        .unwrap();
    merge_tag_by_name(&pool, &TagToMerge::read("basuras", "Basura").unwrap())
        .await
        .unwrap();
    drop(guard);

    let refused = buffer.first_line_saying("a maintainer refused a Tag");
    assert_eq!(refused["tag"], "grosería");
    assert_eq!(refused["problems"], 1);
    assert_eq!(refused["solutions"], 1);
    let allowed = buffer.first_line_saying("a maintainer allowed a Tag");
    assert_eq!(allowed["tag"], "groseria");
    let merged = buffer.first_line_saying("a maintainer merged a Tag");
    assert_eq!(merged["from"], "basuras");
    assert_eq!(merged["into"], "basura");
    assert_eq!(merged["problems"], 1);
    assert_eq!(merged["solutions"], 1);
}
