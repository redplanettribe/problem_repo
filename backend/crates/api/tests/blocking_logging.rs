//! What `backend member block` leaves in the logs, which is all it prints, through the function the
//! `backend` binary calls and the same subscriber it installs, writing to a buffer.
//!
//! A binary of its own with one test, as `vote_logging.rs` is: the subscriber is the test
//! thread's default, and tracing caches per call site whether anything listens, so tests
//! running beside it on other threads without one could hide its lines.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use api::{LogFormat, MemberToBlock, block_by_username, subscriber};
use sqlx::PgPool;

use common::{Buffer, logged_in_member};

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_block_logs_the_members_id_and_how_many_posts_of_each_kind_it_hid_and_never_the_username(
    pool: PgPool,
) {
    let jose = logged_in_member(&pool, "José").await;
    let jose_id = jose.member.id().as_uuid();
    for posts in [
        "INSERT INTO problems (title, description, posted_by)
         SELECT 'Problema', '', $1 FROM generate_series(1, 2)",
        "INSERT INTO solutions (host, host_repository_id, path, name, description, posted_by,
                                created_at, updated_at)
         SELECT 'github.com', n, 'otra/' || n, 'Otra', 'Así.', $1, now(), now()
         FROM generate_series(1, 3) AS n",
    ] {
        sqlx::query(posts)
            .bind(jose_id)
            .execute(&pool)
            .await
            .unwrap();
    }
    let member = MemberToBlock::read("jose", "spam", Some("2030-03-01")).unwrap();
    let key = common::block_list_key();
    let buffer = Buffer::default();
    let writer = buffer.clone();
    let guard = tracing::subscriber::set_default(subscriber(LogFormat::Json, "debug", move || {
        writer.clone()
    }));

    block_by_username(&pool, &key, &member).await.unwrap();
    block_by_username(&pool, &key, &member.hiding_posts())
        .await
        .unwrap();
    drop(guard);

    let log = buffer.text();
    let lines = buffer.lines();
    let blocks: Vec<_> = lines
        .iter()
        .filter(|line| line["message"] == "the Member is Blocked")
        .collect();
    assert_eq!(blocks.len(), 2, "{log}");
    for line in &blocks {
        assert_eq!(line["member_id"], jose_id.to_string(), "{log}");
        assert_eq!(line["reason"], "spam", "{log}");
        assert_eq!(line["until"], "2030-03-01 0:00:00.0 +00:00:00", "{log}");
    }
    for count in ["problems_hidden", "solutions_hidden"] {
        assert!(!blocks[0].contains_key(count), "{log}");
    }
    assert_eq!(blocks[1]["problems_hidden"], 2, "{log}");
    assert_eq!(blocks[1]["solutions_hidden"], 3, "{log}");
    assert!(!log.to_lowercase().contains("jos"), "{log}");
}
