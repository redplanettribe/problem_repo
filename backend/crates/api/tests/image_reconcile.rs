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

use api::{MemoryStore, ReconcileCommandError, StoreAdapter, reconcile_images};
use domain::images::application::{DroppedPictures, ObjectStore};
use sqlx::PgPool;

use common::{LoggedIn, logged_in_member};

/// The **Image** whose objects the store holds.
const KEPT_IMAGE: &str = "0123456789abcdef0123456789abcdef";

/// The **Image** whose objects were deleted after the dump.
const GONE_IMAGE: &str = "11111111111111111111111111111111";

/// The **Avatar** whose object the store holds.
const KEPT_AVATAR: &str = "fedcba9876543210fedcba9876543210";

/// The **Avatar** whose object was deleted after the dump.
const GONE_AVATAR: &str = "22222222222222222222222222222222";

/// Puts an object under each of `keys` in `store`.
async fn put(store: &MemoryStore, keys: &[String]) {
    let adapter = StoreAdapter::Memory(store.clone());
    for key in keys {
        adapter.put(key, b"jpeg".to_vec()).await.unwrap();
    }
}

/// The two objects of the **Image** keyed `key`.
fn image_objects(key: &str) -> [String; 2] {
    [
        format!("images/{key}/1600.jpg"),
        format!("images/{key}/400.jpg"),
    ]
}

/// The object of the **Avatar** keyed `key`.
fn avatar_object(key: &str) -> String {
    format!("avatars/{key}.jpg")
}

/// Stores the **Problem** numbered 1, posted by `poster` an hour ago, holding an **Image**
/// keyed each of `keys`.
async fn problem_with_images(pool: &PgPool, poster: &LoggedIn, keys: &[&str]) {
    sqlx::query(
        "WITH problem AS (
             INSERT INTO problems (title, description, posted_by, created_at, updated_at)
             VALUES ('Falta alumbrado en el parque', 'Desde marzo no hay luz.', $2,
                     now() - interval '1 hour', now() - interval '1 hour')
             RETURNING id
         )
         INSERT INTO problem_images (key, problem_id, width, height, added_at)
         SELECT key, id, 1600, 1200, now() FROM problem, unnest($1::text[]) AS key",
    )
    .bind(keys)
    .bind(poster.member.id().as_uuid())
    .execute(pool)
    .await
    .unwrap();
}

/// Stores the **Solution** numbered 1, posted by `poster` an hour ago, holding an **Image**
/// keyed each of `keys`.
async fn solution_with_images(pool: &PgPool, poster: &LoggedIn, keys: &[&str]) {
    sqlx::query(
        "WITH solution AS (
             INSERT INTO solutions
                 (host, host_repository_id, path, name, description, posted_by, created_at,
                  updated_at)
             VALUES ('github.com', 1, 'minka-ec/mapa-basura', 'Mapa de la basura', 'Así.', $2,
                     now() - interval '1 hour', now() - interval '1 hour')
             RETURNING id
         )
         INSERT INTO problem_images (key, solution_id, width, height, added_at)
         SELECT key, id, 1600, 1200, now() FROM solution, unnest($1::text[]) AS key",
    )
    .bind(keys)
    .bind(poster.member.id().as_uuid())
    .execute(pool)
    .await
    .unwrap();
}

/// Gives `member` the **Avatar** keyed `key`.
async fn with_avatar(pool: &PgPool, member: &LoggedIn, key: &str) {
    sqlx::query("UPDATE members SET avatar_key = $1 WHERE id = $2")
        .bind(key)
        .bind(member.member.id().as_uuid())
        .execute(pool)
        .await
        .unwrap();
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

/// What `backend image reconcile` runs, with `store` as the store.
async fn reconcile(
    pool: &PgPool,
    store: &MemoryStore,
) -> Result<DroppedPictures, ReconcileCommandError> {
    reconcile_images(pool, &StoreAdapter::Memory(store.clone())).await
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn an_image_whose_objects_are_missing_is_dropped_and_one_whose_objects_are_there_is_kept(
    pool: PgPool,
) {
    let ana = logged_in_member(&pool, "Ana").await;
    problem_with_images(&pool, &ana, &[KEPT_IMAGE, GONE_IMAGE]).await;
    sqlx::query(
        "INSERT INTO picture_uploads (kind, member_id, uploaded_at)
         SELECT 'image', $1, now() FROM generate_series(1, 2)",
    )
    .bind(ana.member.id().as_uuid())
    .execute(&pool)
    .await
    .unwrap();
    let before = edit_mark_and_uploads(&pool).await;
    let store = MemoryStore::default();
    put(&store, &image_objects(KEPT_IMAGE)).await;

    let dropped = reconcile(&pool, &store).await.unwrap();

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
    problem_with_images(&pool, &ana, &[KEPT_IMAGE, GONE_IMAGE]).await;
    let store = MemoryStore::default();
    let [large, _] = image_objects(KEPT_IMAGE);
    let [_, small] = image_objects(GONE_IMAGE);
    put(&store, &[large, small]).await;

    let dropped = reconcile(&pool, &store).await.unwrap();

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
    problem_with_images(&pool, &ana, &[on_the_problem]).await;
    solution_with_images(&pool, &ana, &[KEPT_IMAGE, GONE_IMAGE, half_gone]).await;
    let store = MemoryStore::default();
    put(&store, &image_objects(KEPT_IMAGE)).await;
    put(&store, &image_objects(half_gone)[..1]).await;

    let dropped = reconcile(&pool, &store).await.unwrap();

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
    with_avatar(&pool, &ana, KEPT_AVATAR).await;
    with_avatar(&pool, &bea, GONE_AVATAR).await;
    let store = MemoryStore::default();
    put(&store, &[avatar_object(KEPT_AVATAR)]).await;

    let dropped = reconcile(&pool, &store).await.unwrap();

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
    problem_with_images(&pool, &ana, &[KEPT_IMAGE, GONE_IMAGE]).await;
    with_avatar(&pool, &ana, GONE_AVATAR).await;
    let store = MemoryStore::default();
    put(&store, &image_objects(KEPT_IMAGE)).await;
    reconcile(&pool, &store).await.unwrap();

    let dropped = reconcile(&pool, &store).await.unwrap();

    assert_eq!(dropped, DroppedPictures::default());
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_store_that_fails_drops_nothing_and_fails_the_command(pool: PgPool) {
    let ana = logged_in_member(&pool, "Ana").await;
    problem_with_images(&pool, &ana, &[GONE_IMAGE]).await;
    with_avatar(&pool, &ana, GONE_AVATAR).await;
    let store = MemoryStore::default();
    store.fail();

    let outcome = reconcile(&pool, &store).await;

    assert_eq!(outcome, Err(ReconcileCommandError::Store));
    assert_eq!(image_rows(&pool).await, [GONE_IMAGE]);
    assert_eq!(avatar_of(&pool, &ana).await.as_deref(), Some(GONE_AVATAR));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_store_that_holds_nothing_while_rows_point_at_pictures_drops_nothing(pool: PgPool) {
    let ana = logged_in_member(&pool, "Ana").await;
    problem_with_images(&pool, &ana, &[GONE_IMAGE]).await;
    with_avatar(&pool, &ana, GONE_AVATAR).await;

    let outcome = reconcile(&pool, &MemoryStore::default()).await;

    assert_eq!(outcome, Err(ReconcileCommandError::EmptyStore));
    assert_eq!(image_rows(&pool).await, [GONE_IMAGE]);
    assert_eq!(avatar_of(&pool, &ana).await.as_deref(), Some(GONE_AVATAR));
}
