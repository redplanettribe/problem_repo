//! The hourly cleanup's step for pictures (spec #281, "The cleanup and the commands"), through
//! its public entry on a freshly migrated Postgres per test with the memory store: the objects
//! no row points at are deleted once they are more than an hour old, and the log of uploads is
//! pruned of the rows no cap counts. What the store holds only the store shows.
//!
//! Its log line is in `image_cleanup_logging.rs`.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use api::StoreAdapter;
use axum::http::StatusCode;
use domain::problems::PostNumber;
use serde_json::Value;
use sqlx::PgPool;
use time::Duration;

use common::{
    LoggedIn, NewImage, NewProblem, NewSolution, Site, let_sessions_age, logged_in_member, read,
    stored_keys, with_avatar, with_image, with_image_the_store_lacks, with_object, with_problem,
    with_problem_by_nobody, with_solution, with_uploads,
};

/// The key of the **Image** a row points at.
const IMAGE: &str = "0123456789abcdef0123456789abcdef";

/// The key of the **Avatar** a **Member** has.
const AVATAR: &str = "fedcba9876543210fedcba9876543210";

/// Just over the hour an object no row points at is kept for.
const OVER_AN_HOUR: Duration = Duration::minutes(61);

/// Runs the hourly cleanup on `site`.
async fn clean_up(site: &Site) -> Result<(), api::CleanUpError> {
    api::clean_up(
        &site.pool,
        &StoreAdapter::Memory(site.images.clone()),
        &common::block_list_key(),
    )
    .await
}

/// Stores the **Problem** numbered 1, posted by `poster` an hour ago.
async fn problem_posted_by(pool: &PgPool, poster: &LoggedIn) {
    let problem = NewProblem::titled("Falta alumbrado en el parque")
        .described("Desde marzo no hay luz.")
        .posted_ago(Duration::hours(1));
    with_problem(pool, poster, problem).await;
}

/// How many rows the log of uploads holds.
async fn logged_uploads(pool: &PgPool) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM picture_uploads")
        .fetch_one(pool)
        .await
        .unwrap()
}

/// What the poster of the **Problem** numbered 1 reads of adding one more **Image** to it.
async fn image_adding(pool: &PgPool, poster: &LoggedIn) -> Value {
    let response = read(pool, "/api/v1/problems/1", Some(&poster.cookie)).await;
    assert_eq!(response.status, StatusCode::OK);
    response.body["imageAdding"].clone()
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn an_object_no_row_points_at_is_deleted_once_it_is_more_than_an_hour_old(pool: PgPool) {
    let site = Site::new(&pool);
    with_object(&site, "images/old/1600.jpg").await;
    with_object(&site, "avatars/old.jpg").await;
    site.images.let_time_pass(OVER_AN_HOUR);
    with_object(&site, "images/young/1600.jpg").await;
    with_object(&site, "images/young/400.jpg").await;
    site.images.let_time_pass(Duration::minutes(59));

    clean_up(&site).await.unwrap();

    assert_eq!(
        stored_keys(&site).await,
        ["images/young/1600.jpg", "images/young/400.jpg"]
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_objects_of_a_solutions_image_are_kept_at_any_age(pool: PgPool) {
    // The cleanup reads every key of the one table and asks nothing of the post, so the release
    // that knows no Image of a Solution spares them too after a rollback (ADR 0024).
    let ana = logged_in_member(&pool, "Ana").await;
    let solution = NewSolution::named("Mapa de la basura").described("Dice cuándo pasa el camión");
    let problem = with_problem_by_nobody(&pool, NewProblem::titled("Sin recolección")).await;
    let number = with_solution(&pool, &ana, solution, problem).await;
    let site = Site::new(&pool);
    let image = NewImage::keyed(IMAGE);
    with_image(&site, &ana, PostNumber::solution(number), image).await;
    with_object(&site, "images/old/1600.jpg").await;
    let objects = [
        format!("images/{IMAGE}/1600.jpg"),
        format!("images/{IMAGE}/400.jpg"),
    ];
    site.images.let_time_pass(OVER_AN_HOUR);

    clean_up(&site).await.unwrap();

    let mut kept = objects.to_vec();
    kept.sort();
    assert_eq!(stored_keys(&site).await, kept);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_objects_of_a_live_image_and_of_a_live_avatar_are_kept_at_any_age(pool: PgPool) {
    let ana = logged_in_member(&pool, "Ana").await;
    problem_posted_by(&pool, &ana).await;
    let site = Site::new(&pool);
    let image = NewImage::keyed(IMAGE);
    with_image(&site, &ana, PostNumber::problem(1), image).await;
    with_avatar(&site, &ana, AVATAR).await;
    let held = [
        format!("avatars/{AVATAR}.jpg"),
        format!("images/{IMAGE}/1600.jpg"),
        format!("images/{IMAGE}/400.jpg"),
    ];
    // Another key's objects under the names the held ones have.
    with_object(&site, &format!("avatars/{IMAGE}.jpg")).await;
    with_object(&site, &format!("images/{AVATAR}/1600.jpg")).await;
    site.images.let_time_pass(Duration::days(400));

    clean_up(&site).await.unwrap();

    assert_eq!(stored_keys(&site).await, held);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_uploads_older_than_a_day_are_forgotten_and_the_caps_count_the_same(pool: PgPool) {
    let ana = logged_in_member(&pool, "Ana").await;
    problem_posted_by(&pool, &ana).await;
    with_image_the_store_lacks(&pool, PostNumber::problem(1), NewImage::keyed(IMAGE)).await;
    // Ana's first day: three uploads in it reach her cap; the older ones count toward nothing.
    with_uploads(&pool, Some(&ana), "image", 3, Duration::hours(12)).await;
    with_uploads(
        &pool,
        Some(&ana),
        "image",
        5,
        Duration::DAY + Duration::MINUTE,
    )
    .await;
    let before = image_adding(&pool, &ana).await;

    clean_up(&Site::new(&pool)).await.unwrap();

    assert_eq!(logged_uploads(&pool).await, 3);
    assert_eq!(before["refusal"], "firstDay");
    assert_eq!(image_adding(&pool, &ana).await, before);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_store_that_fails_fails_the_cleanup_and_the_other_cleanups_still_run(pool: PgPool) {
    let ana = logged_in_member(&pool, "Ana").await;
    with_uploads(&pool, Some(&ana), "image", 2, Duration::days(2)).await;
    let_sessions_age(&pool, Duration::days(90)).await;
    let site = Site::new(&pool);
    with_object(&site, "avatars/old.jpg").await;
    site.images.let_time_pass(OVER_AN_HOUR);
    site.images.fail();

    let outcome = clean_up(&site).await;

    assert!(outcome.is_err());
    let sessions: i64 = sqlx::query_scalar("SELECT count(*) FROM sessions")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(sessions, 0, "the Members' cleanup ran");
    assert_eq!(
        logged_uploads(&pool).await,
        0,
        "the log of uploads was pruned"
    );
}
