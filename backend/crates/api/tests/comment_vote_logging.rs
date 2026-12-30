//! What casting and withdrawing a **Vote** on a **Comment** leave in the logs (spec #516, story 23),
//! through the use cases over the adapters production uses and the same subscriber the `backend`
//! binary installs, writing to a buffer.
//!
//! A binary of its own with one test, for the reason `common/logging.rs` gives.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use domain::problems::application::VoteError;
use sqlx::PgPool;

use common::{
    PROBLEM, ana_and_two_posts, block, capture_logs, cast_vote_on_comment_as, logged_in_member,
    with_comment, withdraw_vote_on_comment_as,
};

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_vote_on_a_comment_cast_withdrawn_or_refused_never_names_the_member(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let comment = with_comment(&pool, &ana, PROBLEM, "Uno").await;
    let anacleta = logged_in_member(&pool, "Anacleta").await;
    let bertoldo = logged_in_member(&pool, "Bertoldo").await;
    block(&pool, &bertoldo, "spam").await;
    // At `debug`, below production's `info`, so nothing a Vote logs at any level names them.
    let (guard, buffer) = capture_logs("debug");

    for _ in 0..2 {
        let cast = cast_vote_on_comment_as(&pool, &anacleta, comment).await;
        assert_eq!(cast, Ok(()));
    }
    for _ in 0..2 {
        let withdrawn = withdraw_vote_on_comment_as(&pool, &anacleta, comment).await;
        assert_eq!(withdrawn, Ok(()));
    }
    let no_comment = cast_vote_on_comment_as(&pool, &anacleta, comment + 1).await;
    let refused = cast_vote_on_comment_as(&pool, &bertoldo, comment).await;
    drop(guard);

    assert_eq!(no_comment, Err(VoteError::NotFound));
    assert_eq!(refused, Err(VoteError::Blocked));
    let logs = buffer.text();
    assert!(
        logs.contains("comment_votes"),
        "the driver's statements are captured: {logs}"
    );
    for member in [&anacleta, &bertoldo] {
        let id = member.member.id().as_uuid().to_string();
        assert!(!logs.contains(&id), "{logs}");
    }
    for name in ["Anacleta", "Bertoldo"] {
        assert!(!logs.contains(name), "{logs}");
    }
}
