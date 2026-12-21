//! `backend image reconcile`, which a maintainer runs last after the restore of a database
//! backup (spec #281, "The cleanup and the commands"; ADR 0024): a picture deleted after the
//! dump comes back as a row with no object, and the command drops it. Called through the
//! function the `api` crate re-exports, on a freshly migrated Postgres per test with the memory
//! store, as `removals_after_a_restore.rs` calls the restore's other commands; what the rows
//! hold only the database shows, and what the store holds only the store.
//!
//! Its log line is in `reconcile_command_logging.rs`.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use api::{ReconcileCommandError, StoreAdapter, reconcile_images};
use domain::images::application::DroppedPictures;
use domain::problems::PostNumber;
use sqlx::PgPool;
use time::Duration;

use common::{
    LoggedIn, NewImage, NewProblem, NewSolution, Site, leave_problems_never_edited,
    leave_solutions_never_edited, logged_in_member, with_avatar, with_avatar_the_store_lacks,
    with_image, with_image_the_store_lacks, with_object, with_problem, with_solution, with_uploads,
};

/// The **Problem** numbered 1, as its **Images** name it.
const THE_PROBLEM: PostNumber = PostNumber::problem(1);

/// The **Solution** numbered 1, as its **Images** name it.
const THE_SOLUTION: PostNumber = PostNumber::solution(1);

/// The **Image** whose objects the store holds.
const KEPT_IMAGE: &str = "0123456789abcdef0123456789abcdef";

/// The **Image** whose objects were deleted after the dump.
const GONE_IMAGE: &str = "11111111111111111111111111111111";

/// The **Avatar** whose object the store holds.
const KEPT_AVATAR: &str = "fedcba9876543210fedcba9876543210";

/// The **Avatar** whose object was deleted after the dump.
const GONE_AVATAR: &str = "22222222222222222222222222222222";

/// The two objects of the **Image** keyed `key`.
fn image_objects(key: &str) -> [String; 2] {
    [
        format!("images/{key}/1600.jpg"),
        format!("images/{key}/400.jpg"),
    ]
}

/// Stores the **Problem** numbered 1, posted by `poster` an hour ago.
async fn problem_posted_by(pool: &PgPool, poster: &LoggedIn) {
    let problem = NewProblem::titled("Falta alumbrado en el parque")
        .described("Desde marzo no hay luz.")
        .posted_ago(Duration::hours(1));
    with_problem(pool, poster, problem).await;
}

/// Stores the **Solution** numbered 1, posted by `poster` an hour ago for the
/// **Problem** numbered 1.
async fn solution_posted_by(pool: &PgPool, poster: &LoggedIn) {
    let solution = NewSolution::named("Mapa de la basura")
        .described("Así.")
        .posted_ago(Duration::hours(1));
    with_solution(pool, poster, solution, 1).await;
}

/// The key of every **Image** row, in order.
async fn image_rows(pool: &PgPool) -> Vec<String> {
    sqlx::query_scalar("SELECT key FROM problem_images ORDER BY key")
        .fetch_all(pool)
        .await
        .unwrap()
}

/// The **Avatar** key of `member`, if they have one.
async fn avatar_of(pool: &PgPool, member: &LoggedIn) -> Option<String> {
    sqlx::query_scalar("SELECT avatar_key FROM members WHERE id = $1")
        .bind(member.member.id().as_uuid())
        .fetch_one(pool)
        .await
        .unwrap()
}

/// When the **Problem** numbered 1 was last edited, and how many uploads the log holds.
async fn edit_mark_and_uploads(pool: &PgPool) -> (Option<time::OffsetDateTime>, i64) {
    let edited = sqlx::query_scalar("SELECT edited_at FROM problems WHERE number = 1")
        .fetch_one(pool)
        .await
        .unwrap();
    let uploads = sqlx::query_scalar("SELECT count(*) FROM picture_uploads")
        .fetch_one(pool)
        .await
        .unwrap();
    (edited, uploads)
}

/// What `backend image reconcile` runs on `site`.
async fn reconcile(site: &Site) -> Result<DroppedPictures, ReconcileCommandError> {
    reconcile_images(&site.pool, &StoreAdapter::Memory(site.images.clone())).await
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn an_image_whose_objects_are_missing_is_dropped_and_one_whose_objects_are_there_is_kept(
    pool: PgPool,
) {
    let ana = logged_in_member(&pool, "Ana").await;
    let site = Site::new(&pool);
    problem_posted_by(&pool, &ana).await;
    with_image(&site, &ana, THE_PROBLEM, NewImage::keyed(KEPT_IMAGE)).await;
    // Adding the Image marked the Problem edited, and the test asserts that dropping one does not.
    leave_problems_never_edited(&pool).await;
    with_image_the_store_lacks(&pool, THE_PROBLEM, NewImage::keyed(GONE_IMAGE)).await;
    with_uploads(&pool, Some(&ana), "image", 1, Duration::ZERO).await;
    let before = edit_mark_and_uploads(&pool).await;

    let dropped = reconcile(&site).await.unwrap();

    assert_eq!(
        dropped,
        DroppedPictures {
            images_of_problems: 1,
            ..DroppedPictures::default()
        }
    );
    assert_eq!(image_rows(&pool).await, [KEPT_IMAGE]);
    // As a maintainer's erasure: the poster did not edit, and the uploads still count.
    assert_eq!(edit_mark_and_uploads(&pool).await, before);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn an_image_missing_either_of_its_two_objects_is_dropped(pool: PgPool) {
    let ana = logged_in_member(&pool, "Ana").await;
    let site = Site::new(&pool);
    problem_posted_by(&pool, &ana).await;
    with_image_the_store_lacks(&pool, THE_PROBLEM, NewImage::keyed(KEPT_IMAGE)).await;
    with_image_the_store_lacks(&pool, THE_PROBLEM, NewImage::keyed(GONE_IMAGE)).await;
    let [large, _] = image_objects(KEPT_IMAGE);
    let [_, small] = image_objects(GONE_IMAGE);
    with_object(&site, &large).await;
    with_object(&site, &small).await;

    let dropped = reconcile(&site).await.unwrap();

    assert_eq!(dropped.images_of_problems, 2);
    assert!(image_rows(&pool).await.is_empty());
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_solutions_image_is_dropped_or_kept_as_a_problems_and_each_kind_is_counted_apart(
    pool: PgPool,
) {
    let ana = logged_in_member(&pool, "Ana").await;
    let half_gone = "33333333333333333333333333333333";
    let on_the_problem = "44444444444444444444444444444444";
    let site = Site::new(&pool);
    problem_posted_by(&pool, &ana).await;
    with_image_the_store_lacks(&pool, THE_PROBLEM, NewImage::keyed(on_the_problem)).await;
    solution_posted_by(&pool, &ana).await;
    with_image(&site, &ana, THE_SOLUTION, NewImage::keyed(KEPT_IMAGE)).await;
    // Adding the Image marked the Solution edited, and the test asserts that dropping one does not.
    leave_solutions_never_edited(&pool).await;
    with_image_the_store_lacks(&pool, THE_SOLUTION, NewImage::keyed(GONE_IMAGE)).await;
    with_image_the_store_lacks(&pool, THE_SOLUTION, NewImage::keyed(half_gone)).await;
    let [large, _] = image_objects(half_gone);
    with_object(&site, &large).await;

    let dropped = reconcile(&site).await.unwrap();

    assert_eq!(
        dropped,
        DroppedPictures {
            images_of_problems: 1,
            images_of_solutions: 2,
            avatars: 0
        }
    );
    assert_eq!(image_rows(&pool).await, [KEPT_IMAGE]);
    let edited: Option<time::OffsetDateTime> =
        sqlx::query_scalar("SELECT edited_at FROM solutions WHERE number = 1")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(edited, None);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn an_avatar_whose_object_is_missing_is_cleared_and_one_whose_object_is_there_is_kept(
    pool: PgPool,
) {
    let ana = logged_in_member(&pool, "Ana").await;
    let bea = logged_in_member(&pool, "Bea").await;
    let site = Site::new(&pool);
    with_avatar(&site, &ana, KEPT_AVATAR).await;
    with_avatar_the_store_lacks(&pool, &bea, GONE_AVATAR).await;

    let dropped = reconcile(&site).await.unwrap();

    assert_eq!(
        dropped,
        DroppedPictures {
            avatars: 1,
            ..DroppedPictures::default()
        }
    );
    assert_eq!(avatar_of(&pool, &ana).await.as_deref(), Some(KEPT_AVATAR));
    assert_eq!(avatar_of(&pool, &bea).await, None);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_second_run_drops_nothing_more(pool: PgPool) {
    let ana = logged_in_member(&pool, "Ana").await;
    let site = Site::new(&pool);
    problem_posted_by(&pool, &ana).await;
    with_image(&site, &ana, THE_PROBLEM, NewImage::keyed(KEPT_IMAGE)).await;
    with_image_the_store_lacks(&pool, THE_PROBLEM, NewImage::keyed(GONE_IMAGE)).await;
    with_avatar_the_store_lacks(&pool, &ana, GONE_AVATAR).await;
    reconcile(&site).await.unwrap();

    let dropped = reconcile(&site).await.unwrap();

    assert_eq!(dropped, DroppedPictures::default());
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_store_that_fails_drops_nothing_and_fails_the_command(pool: PgPool) {
    let ana = logged_in_member(&pool, "Ana").await;
    problem_posted_by(&pool, &ana).await;
    with_image_the_store_lacks(&pool, THE_PROBLEM, NewImage::keyed(GONE_IMAGE)).await;
    with_avatar_the_store_lacks(&pool, &ana, GONE_AVATAR).await;
    let site = Site::new(&pool);
    site.images.fail();

    let outcome = reconcile(&site).await;

    assert_eq!(outcome, Err(ReconcileCommandError::Store));
    assert_eq!(image_rows(&pool).await, [GONE_IMAGE]);
    assert_eq!(avatar_of(&pool, &ana).await.as_deref(), Some(GONE_AVATAR));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_store_that_holds_nothing_while_rows_point_at_pictures_drops_nothing(pool: PgPool) {
    let ana = logged_in_member(&pool, "Ana").await;
    problem_posted_by(&pool, &ana).await;
    with_image_the_store_lacks(&pool, THE_PROBLEM, NewImage::keyed(GONE_IMAGE)).await;
    with_avatar_the_store_lacks(&pool, &ana, GONE_AVATAR).await;

    let outcome = reconcile(&Site::new(&pool)).await;

    assert_eq!(outcome, Err(ReconcileCommandError::EmptyStore));
    assert_eq!(image_rows(&pool).await, [GONE_IMAGE]);
    assert_eq!(avatar_of(&pool, &ana).await.as_deref(), Some(GONE_AVATAR));
}
