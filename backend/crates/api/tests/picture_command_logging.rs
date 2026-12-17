//! What `backend image remove` and `backend member remove-avatar` leave in the logs, through
//! the functions the `backend` binary calls and the same subscriber it installs, writing to a
//! buffer: what each erased, and nothing the picture shows nor whose it was by name.
//!
//! A binary of its own with one test, as `remove_command_logging.rs` is: the subscriber is the
//! test thread's default, and tracing caches per call site whether anything listens, so tests
//! running beside it on other threads without one could hide its lines.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use api::{
    ImageToRemove, LogFormat, MemoryStore, StoreAdapter, remove_avatar_by_username,
    remove_image_by_key, subscriber,
};
use sqlx::PgPool;

use common::{Buffer, logged_in_member};

const TITLE: &str = "Falta alumbrado en el parque";
const DESCRIPTION: &str = "Desde marzo no hay luz.";
const IMAGE_DESCRIPTION: &str = "La casa de Ana con su número";
const IMAGE_KEY: &str = "0123456789abcdef0123456789abcdef";
const SOLUTION_IMAGE_KEY: &str = "11111111111111111111111111111111";
const PATH: &str = "minka-ec/mapa-basura";
const NAME: &str = "Mapa de la basura";
const AVATAR_KEY: &str = "fedcba9876543210fedcba9876543210";

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn each_command_logs_what_it_erased_and_nothing_the_picture_shows_nor_the_username(
    pool: PgPool,
) {
    let ana = logged_in_member(&pool, "Ana").await;
    sqlx::query("INSERT INTO problems (title, description, posted_by) VALUES ($1, $2, $3)")
        .bind(TITLE)
        .bind(DESCRIPTION)
        .bind(ana.member.id().as_uuid())
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO problem_images (key, problem_id, description, width, height, added_at)
         SELECT $1, id, $2, 1600, 1200, now() FROM problems",
    )
    .bind(IMAGE_KEY)
    .bind(IMAGE_DESCRIPTION)
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "WITH solution AS (
             INSERT INTO solutions (host, host_repository_id, path, name, description, posted_by,
                                    created_at, updated_at)
             VALUES ('github.com', 1, $2, $3, 'Así.', $4, now(), now())
             RETURNING id
         )
         INSERT INTO problem_images (key, solution_id, description, width, height, added_at)
         SELECT $1, id, $5, 1600, 1200, now() FROM solution",
    )
    .bind(SOLUTION_IMAGE_KEY)
    .bind(PATH)
    .bind(NAME)
    .bind(ana.member.id().as_uuid())
    .bind(IMAGE_DESCRIPTION)
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query("UPDATE members SET avatar_key = $1")
        .bind(AVATAR_KEY)
        .execute(&pool)
        .await
        .unwrap();
    let store = StoreAdapter::Memory(MemoryStore::default());
    let image = ImageToRemove::read(IMAGE_KEY).unwrap();
    let of_the_solution = ImageToRemove::read(SOLUTION_IMAGE_KEY).unwrap();
    let buffer = Buffer::default();
    let writer = buffer.clone();
    // At `debug`, below production's `info`, so nothing either command logs at any level holds
    // what the picture shows.
    let guard = tracing::subscriber::set_default(subscriber(LogFormat::Json, "debug", move || {
        writer.clone()
    }));

    let image_removed = remove_image_by_key(&pool, &store, &image).await;
    let solution_image_removed = remove_image_by_key(&pool, &store, &of_the_solution).await;
    let avatar_removed =
        remove_avatar_by_username(&pool, &store, &common::block_list_key(), "ana").await;
    drop(guard);

    image_removed.unwrap();
    solution_image_removed.unwrap();
    avatar_removed.unwrap();
    let logs = buffer.text();
    for text in [
        TITLE,
        DESCRIPTION,
        IMAGE_DESCRIPTION,
        PATH,
        NAME,
        "alumbrado",
        "casa",
        "Ana",
        "\"ana\"",
        AVATAR_KEY,
    ] {
        assert!(!logs.contains(text), "{text:?} in {logs}");
    }
    let lines = buffer.lines();
    let line = |message: &str| {
        lines
            .iter()
            .find(|line| line["message"] == message)
            .unwrap_or_else(|| panic!("{message:?} is logged: {logs}"))
            .clone()
    };
    // Both posts are numbered 1, so only the kind says which the Image was on.
    let erased: Vec<_> = lines
        .iter()
        .filter(|line| line["message"] == "a maintainer erased an Image")
        .collect();
    assert_eq!(erased.len(), 2, "{logs}");
    for (line, kind, key) in [
        (erased[0], "problem", IMAGE_KEY),
        (erased[1], "solution", SOLUTION_IMAGE_KEY),
    ] {
        assert_eq!(line["level"], "info");
        assert_eq!(line["kind"], kind);
        assert_eq!(line["number"], 1);
        assert_eq!(line["key"], key);
    }
    let avatar = line("a maintainer removed a Member's Avatar");
    assert_eq!(avatar["level"], "info");
    assert_eq!(avatar["member_id"], ana.member.id().to_string());
}
