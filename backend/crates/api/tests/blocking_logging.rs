//! What `backend member block` leaves in the logs, which is all it prints, through the function the
//! `backend` binary calls and the same subscriber it installs, writing to a buffer.
//!
//! A binary of its own with one test, for the reason `common/logging.rs` gives.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use api::{MemberToBlock, block_by_username};
use sqlx::PgPool;

use common::{
    NewProblem, NewSolution, PROBLEM, capture_logs, logged_in_member, with_comment, with_problems,
    with_reply, with_solutions,
};

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_block_logs_the_members_id_and_how_many_of_each_it_hid_and_never_a_text_or_the_username(
    pool: PgPool,
) {
    let jose = logged_in_member(&pool, "José").await;
    let jose_id = jose.member.id().as_uuid();
    with_problems(&pool, &jose, 2, &NewProblem::titled("Problema")).await;
    with_solutions(&pool, &jose, 3, &NewSolution::named("Otra"), 1).await;
    let comment = with_comment(&pool, &jose, PROBLEM, "Compren ofertas").await;
    for text in ["Más ofertas", "Otras ofertas", "Ofertas de nuevo"] {
        with_reply(&pool, &jose, comment, text).await;
    }
    let member = MemberToBlock::read("jose", "spam", Some("2030-03-01")).unwrap();
    let key = common::block_list_key();
    let (guard, buffer) = capture_logs("debug");

    block_by_username(&pool, &key, &member).await.unwrap();
    block_by_username(&pool, &key, &member.hiding_posts())
        .await
        .unwrap();
    drop(guard);

    let log = buffer.text();
    let blocks = buffer.lines_saying("the Member is Blocked");
    assert_eq!(blocks.len(), 2, "{log}");
    for line in &blocks {
        assert_eq!(line["member_id"], jose_id.to_string(), "{log}");
        assert_eq!(line["reason"], "spam", "{log}");
        assert_eq!(line["until"], "2030-03-01 0:00:00.0 +00:00:00", "{log}");
    }
    for count in ["problems_hidden", "solutions_hidden", "comments_hidden"] {
        assert!(!blocks[0].contains_key(count), "{log}");
    }
    assert_eq!(blocks[1]["problems_hidden"], 2, "{log}");
    assert_eq!(blocks[1]["solutions_hidden"], 3, "{log}");
    assert_eq!(blocks[1]["comments_hidden"], 4, "{log}");
    assert!(!log.to_lowercase().contains("jos"), "{log}");
    assert!(!log.to_lowercase().contains("ofertas"), "{log}");
}
