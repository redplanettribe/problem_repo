//! What leaving the site with every **Comment** removed, and applying such a leave again after a
//! restore, write in the logs, through the router and the function the `backend` binary calls and the
//! same subscriber it installs, writing to a buffer.
//!
//! A binary of its own with one test, for the reason `common/logging.rs` gives.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use sqlx::PgPool;

use common::{
    PROBLEM, ana_and_two_posts, back_up, block_list_key, capture_logs, leave_by_the_form,
    leave_removing_comments, logged_in_member, restore, with_comment, with_reply,
};

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_leave_logs_whether_the_comments_went_and_never_a_text_or_who_left(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Bertoldo").await;
    let carla = logged_in_member(&pool, "Carlota").await;
    for member in [&beto, &carla] {
        let comment = with_comment(&pool, member, PROBLEM, "Llamen al 0991234567").await;
        with_reply(&pool, &ana, comment, "Llamen a Marco").await;
    }
    let backup = back_up(&pool).await;
    // At `debug`, below production's `info`, so nothing a leave logs at any level holds text.
    let (guard, buffer) = capture_logs("debug");

    leave_removing_comments(&pool, &beto).await;
    leave_by_the_form(&pool, &carla).await;
    let saved = api::list_departures(&pool).await.unwrap();
    restore(&pool, &backup).await;
    let reapplied = api::reapply_leaves(&pool, &block_list_key(), &saved).await;
    drop(guard);

    assert_eq!(reapplied.unwrap().erased_again, 2);
    let logs = buffer.text();
    let ids = [&beto, &carla].map(|member| member.member.id().to_string());
    let names = ["Bertoldo", "bertoldo", "Carlota", "carlota"];
    let texts = ["Llamen", "0991234567", "Marco"];
    for kept_out in names
        .iter()
        .chain(&texts)
        .copied()
        .chain(ids.iter().map(String::as_str))
    {
        assert!(!logs.contains(kept_out), "{kept_out:?} in {logs}");
    }
    let removed: Vec<_> = buffer
        .lines_saying("a Member left the site")
        .iter()
        .map(|line| line["comments_removed"].as_bool())
        .collect();
    assert_eq!(removed, [Some(true), Some(false)]);
}
