//! What **Leaving the site** does to **Comments** (ADRs 0017 and 0022; spec #480, "Leaving the
//! site"; story 30), on a freshly migrated Postgres per test: they stay, posted by nobody, with
//! the **Replies** under them, and the record of each one **Removed** forgets who posted it.
//!
//! The leave itself is in `leave.rs`.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use axum::http::StatusCode;
use serde_json::Value;
use sqlx::PgPool;

use common::{
    LoggedIn, PROBLEM, SOLUTION, ana_and_two_posts, back_up, comment_hides, comment_records, count,
    hide_comment_by_command, leave_by_command, leave_by_the_form, lock_comment, lock_post,
    logged_in_member, read_as, remove_comment_as, remove_comment_by_command, restore, rows_in,
    stored_comments, thread_uri, until_a_statement_waits, with_avatar_the_store_lacks,
    with_comment, with_reply,
};

const AVATAR: &str = "0123456789abcdef0123456789abcdef";

/// The number and the **Username** of who posted each stored **Comment**, by number.
async fn posters(pool: &PgPool) -> Vec<(i64, Option<String>)> {
    let rows = stored_comments(pool).await.into_iter();
    rows.map(|row| (row.number, row.posted_by)).collect()
}

/// The number of each record of a **Removed** **Comment** and the **Username** it names.
async fn recorded_posters(pool: &PgPool) -> Vec<(i64, Option<String>)> {
    let records = comment_records(pool).await.into_iter();
    records
        .map(|record| (record.number, record.posted_by))
        .collect()
}

/// José, who has an **Avatar** and wrote, under each of Ana's two **Posts**, a **Comment** that Ana
/// answered and a **Reply** under one of Ana's.
async fn ana_and_jose_commented(pool: &PgPool) -> (LoggedIn, LoggedIn) {
    let ana = ana_and_two_posts(pool).await;
    let jose = logged_in_member(pool, "José").await;
    with_avatar_the_store_lacks(pool, &jose, AVATAR).await;
    for post in [PROBLEM, SOLUTION] {
        let by_jose = with_comment(pool, &jose, post, "¿Desde cuándo?").await;
        with_reply(pool, &ana, by_jose, "Desde mayo.").await;
        let by_ana = with_comment(pool, &ana, post, "Sigue igual.").await;
        with_reply(pool, &jose, by_ana, "Aquí también.").await;
    }
    (ana, jose)
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn their_comments_and_replies_stay_as_they_were_with_nobody_as_their_poster(pool: PgPool) {
    let (ana, jose) = ana_and_jose_commented(&pool).await;
    let mut before = Vec::new();
    for post in [PROBLEM, SOLUTION] {
        let thread = read_as(&pool, &thread_uri(post), None).await;
        assert_eq!(thread.status, StatusCode::OK);
        assert_eq!(thread.body["comments"][0]["avatarKey"], AVATAR);
        before.push(thread.body);
    }

    leave_by_the_form(&pool, &jose).await;

    for (post, mut expected) in [PROBLEM, SOLUTION].into_iter().zip(before) {
        let comments = &mut expected["comments"];
        for theirs in ["/0", "/1/replies/0"] {
            let comment = comments.pointer_mut(theirs).unwrap();
            comment["postedBy"] = Value::Null;
            comment["avatarKey"] = Value::Null;
        }
        assert_eq!(
            read_as(&pool, &thread_uri(post), Some(&ana)).await.body,
            expected
        );
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn one_under_their_own_post_no_longer_says_who_posted_the_post_wrote_it(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    for post in [PROBLEM, SOLUTION] {
        with_comment(&pool, &ana, post, "Sigue igual.").await;
    }

    leave_by_the_form(&pool, &ana).await;

    for post in [PROBLEM, SOLUTION] {
        let thread = read_as(&pool, &thread_uri(post), None).await.body;
        assert_eq!(thread["comments"][0]["byThePoster"], false);
        assert_eq!(thread["comments"][0]["postedBy"], Value::Null);
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn no_record_of_a_removed_comment_names_them_and_those_of_others_do(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let jose = logged_in_member(&pool, "José").await;
    // By their own hand, over a Reply that stays, and by a maintainer's.
    let own = with_comment(&pool, &jose, PROBLEM, "Uno").await;
    with_reply(&pool, &ana, own, "Dos").await;
    let by_command = with_comment(&pool, &jose, SOLUTION, "Tres").await;
    let anas = with_comment(&pool, &ana, SOLUTION, "Cuatro").await;
    remove_comment_as(&pool, &jose, own).await.unwrap();
    remove_comment_by_command(&pool, by_command).await.unwrap();
    remove_comment_as(&pool, &ana, anas).await.unwrap();
    let named = |jose: Option<&str>| {
        let jose = jose.map(str::to_owned);
        [
            (own, jose.clone()),
            (by_command, jose),
            (anas, Some("Ana".to_owned())),
        ]
    };
    assert_eq!(recorded_posters(&pool).await, named(Some("José")));

    leave_by_the_form(&pool, &jose).await;

    assert_eq!(recorded_posters(&pool).await, named(None));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_hidden_one_stays_hidden_and_the_operators_command_does_what_the_button_does(
    pool: PgPool,
) {
    ana_and_two_posts(&pool).await;
    let jose = logged_in_member(&pool, "José").await;
    let hidden = with_comment(&pool, &jose, PROBLEM, "Compren aquí").await;
    hide_comment_by_command(&pool, hidden).await.unwrap();
    let hides = comment_hides(&pool).await;

    leave_by_command(&pool, &jose).await;

    assert_eq!(posters(&pool).await, [(hidden, None)]);
    assert_eq!(comment_hides(&pool).await, hides);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_leave_applied_again_after_a_restore_leaves_them_as_the_leave_did(pool: PgPool) {
    const TABLES: [&str; 2] = ["comments", "removed_comments"];
    let (_, jose) = ana_and_jose_commented(&pool).await;
    let removed = with_comment(&pool, &jose, PROBLEM, "Otro").await;
    remove_comment_as(&pool, &jose, removed).await.unwrap();
    let backup = back_up(&pool).await;
    leave_by_the_form(&pool, &jose).await;
    let after_the_leave = rows_in(&pool, &TABLES).await;
    let saved = api::list_departures(&pool).await.unwrap();
    restore(&pool, &backup).await;
    assert_ne!(rows_in(&pool, &TABLES).await, after_the_leave);

    api::reapply_leaves(&pool, &common::block_list_key(), &saved)
        .await
        .unwrap();

    assert_eq!(rows_in(&pool, &TABLES).await, after_the_leave);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_leave_waits_for_the_post_before_it_holds_any_comment_under_it(pool: PgPool) {
    ana_and_two_posts(&pool).await;
    for (post, name) in [(PROBLEM, "José"), (SOLUTION, "Beto")] {
        let member = logged_in_member(&pool, name).await;
        let comment = with_comment(&pool, &member, post, "Uno").await;
        let mut held = pool.begin().await.unwrap();
        lock_post(&mut held, post).await;

        // What removes a Post holds it and then takes its Comments, as is done here: were the
        // leave holding one already, each would wait for the other.
        tokio::join!(leave_by_the_form(&pool, &member), async {
            until_a_statement_waits(&pool).await;
            lock_comment(&mut held, comment).await;
            held.commit().await.unwrap();
        });
    }
    assert_eq!(posters(&pool).await, [(1, None), (2, None)]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_leave_takes_the_problems_they_commented_under_before_the_solutions(pool: PgPool) {
    let (_, jose) = ana_and_jose_commented(&pool).await;
    let mut held = pool.begin().await.unwrap();
    lock_post(&mut held, PROBLEM).await;

    // A block takes the two in this order, as is done here: were the leave holding the Solution
    // already, each would wait for the other.
    tokio::join!(leave_by_the_form(&pool, &jose), async {
        until_a_statement_waits(&pool).await;
        lock_post(&mut held, SOLUTION).await;
        held.commit().await.unwrap();
    });

    assert_eq!(count(&pool, "members").await, 1);
}
