//! What **Leaving the site** does to **Comments** (ADRs 0017 and 0022; spec #480, "Leaving the
//! site"; story 30), on a freshly migrated Postgres per test: they stay, posted by nobody, with
//! the **Replies** under them, and the record of each one **Removed** forgets who posted it. With the
//! box ticked, or `--remove-comments`, every one is **Removed** instead (stories 31 and 33), and a
//! leave applied again after a restore does what the **Member** chose. The **Votes** they cast on
//! **Comments** go either way, and those of others stay on what stays (spec #516).
//!
//! The leave itself is in `leave.rs`.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use api::{list_departures, reapply_leaves};
use axum::http::StatusCode;
use domain::problems::PostNumber;
use serde_json::Value;
use sqlx::PgPool;
use time::OffsetDateTime;

use common::{
    LoggedIn, NewProblem, PROBLEM, SOLUTION, ana_and_two_posts, back_up, block_list_key,
    comment_hides, comment_records, count, hide_comment_by_command, hide_problem, hide_solution,
    insert_reply, leave_by_command, leave_by_the_form, leave_removing_comments,
    leave_removing_comments_by_command, lock_comment, lock_post, lock_votes_on_comment,
    logged_in_member, read_as, remove_comment_as, remove_comment_by_command, restore, rows_in,
    stored_comments, thread_uri, unlocked, until_a_statement_waits, vote_as, votes_on_comments,
    with_avatar_the_store_lacks, with_comment, with_comment_report, with_problem, with_reply,
    with_votes_on_comments,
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
    let (_, jose) = ana_and_jose_commented(&pool).await;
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
        assert_eq!(read_as(&pool, &thread_uri(post), None).await.body, expected);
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
async fn their_votes_on_comments_go_and_those_of_others_on_theirs_stay(pool: PgPool) {
    let (ana, jose) = ana_and_jose_commented(&pool).await;
    let hidden = with_comment(&pool, &jose, PROBLEM, "Compren aquí").await;
    let rows = stored_comments(&pool).await.into_iter();
    let every_one: Vec<_> = rows.map(|row| row.number).collect();
    with_votes_on_comments(&pool, &[&ana, &jose], &every_one).await;
    hide_comment_by_command(&pool, hidden).await.unwrap();

    leave_by_the_form(&pool, &jose).await;

    let anas = every_one.iter().map(|number| (*number, "Ana".to_owned()));
    assert_eq!(votes_on_comments(&pool).await, anas.collect::<Vec<_>>());
    assert_eq!(count(&pool, "comment_votes").await, 9);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_leave_takes_their_votes_on_comments_first_and_in_the_order_of_their_key(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let jose = logged_in_member(&pool, "José").await;
    let first = with_comment(&pool, &ana, PROBLEM, "Uno").await;
    let second = with_comment(&pool, &ana, SOLUTION, "Dos").await;
    // Cast the other way round, so that the order they are stored in is not that of their key.
    with_votes_on_comments(&pool, &[&jose], &[second, first]).await;
    vote_as(&pool, &jose, PROBLEM.number, "").await;
    let mut held = pool.begin().await.unwrap();
    lock_votes_on_comment(&mut held, first).await;

    // The removal of a Post holds the first of them, then takes the next and the Votes on the Post.
    tokio::join!(leave_by_the_form(&pool, &jose), async {
        until_a_statement_waits(&pool).await;
        assert_eq!(unlocked(&pool, "comment_votes").await, 1);
        assert_eq!(unlocked(&pool, "votes").await, 1);
        held.commit().await.unwrap();
    });

    assert_eq!(count(&pool, "members").await, 1);
    assert_eq!(count(&pool, "comment_votes").await, 0);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_leave_applied_again_after_a_restore_leaves_them_as_the_leave_did(pool: PgPool) {
    const TABLES: [&str; 3] = ["comments", "comment_votes", "removed_comments"];
    let (ana, jose) = ana_and_jose_commented(&pool).await;
    let voted = with_comment(&pool, &jose, SOLUTION, "Gracias").await;
    with_votes_on_comments(&pool, &[&ana, &jose], &[voted]).await;
    let removed = with_comment(&pool, &jose, PROBLEM, "Otro").await;
    remove_comment_as(&pool, &jose, removed).await.unwrap();
    let backup = back_up(&pool).await;
    leave_by_the_form(&pool, &jose).await;
    let after_the_leave = rows_in(&pool, &TABLES).await;
    let saved = list_departures(&pool).await.unwrap();
    restore(&pool, &backup).await;
    assert_ne!(rows_in(&pool, &TABLES).await, after_the_leave);

    reapply_leaves(&pool, &block_list_key(), &saved)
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

// With the box ticked.

/// Every state one of José's can be in, under Ana's two **Posts**, which are then **Hidden**, each
/// with a **Vote** of both.
struct JosesComments {
    jose: LoggedIn,
    /// Every one of his that is there.
    his: Vec<i64>,
    /// What is left of the threads once his went: each number, and its text, none for a placeholder.
    left: Vec<(i64, Option<String>)>,
}

async fn joses_comments_in_every_state(pool: &PgPool) -> JosesComments {
    let ana = ana_and_two_posts(pool).await;
    let jose = logged_in_member(pool, "José").await;
    let mut his = Vec::new();
    let mut left = Vec::new();
    for post in [PROBLEM, SOLUTION] {
        // Answered by Ana and by himself: a placeholder over Ana's Reply.
        let answered = with_comment(pool, &jose, post, "Uno").await;
        let anas_reply = with_reply(pool, &ana, answered, "Dos").await;
        let own_reply = with_reply(pool, &jose, answered, "Tres").await;
        // Answered by himself alone, and by nobody, Hidden: no row.
        let alone = with_comment(pool, &jose, post, "Cuatro").await;
        let own_replies = [
            with_reply(pool, &jose, alone, "Cinco").await,
            with_reply(pool, &jose, alone, "Seis").await,
        ];
        let hidden = with_comment(pool, &jose, post, "Compren aquí").await;
        with_votes_on_comments(pool, &[&ana, &jose], &[hidden]).await;
        hide_comment_by_command(pool, hidden).await.unwrap();
        with_comment_report(pool, hidden).await;
        // Under Ana's Comment, which stays, and under a placeholder of hers, which goes with it.
        let anas = with_comment(pool, &ana, post, "Siete").await;
        let under_anas = with_reply(pool, &jose, anas, "Ocho").await;
        let removed = with_comment(pool, &ana, post, "Nueve").await;
        let last_reply = with_reply(pool, &jose, removed, "Diez").await;
        remove_comment_as(pool, &ana, removed).await.unwrap();
        let shown = [
            answered, anas_reply, own_reply, alone, anas, under_anas, last_reply,
        ];
        with_votes_on_comments(pool, &[&ana, &jose], &shown).await;
        with_votes_on_comments(pool, &[&ana, &jose], &own_replies).await;
        his.extend([answered, own_reply, alone]);
        his.extend(own_replies);
        his.extend([hidden, under_anas, last_reply]);
        left.extend([
            (answered, None),
            (anas_reply, Some("Dos".to_owned())),
            (anas, Some("Siete".to_owned())),
        ]);
    }
    hide_problem(pool, PROBLEM.number, "other", None).await;
    hide_solution(pool, SOLUTION.number, "other", None).await;
    JosesComments { jose, his, left }
}

/// Asserts that every **Comment** of José's was **Removed** as he left, each with its record.
async fn assert_every_one_is_removed(pool: &PgPool, comments: &JosesComments) {
    let stored = stored_comments(pool).await.into_iter();
    let stored: Vec<_> = stored.map(|row| (row.number, row.text)).collect();
    assert_eq!(stored, comments.left);
    let (departed_at, removed): (OffsetDateTime, bool) =
        sqlx::query_as("SELECT departed_at, comments_removed FROM departures")
            .fetch_one(pool)
            .await
            .unwrap();
    assert!(removed);
    let records = comment_records(pool).await.into_iter();
    // Ana's two are recorded with her name.
    let of_his: Vec<_> = records
        .filter(|record| record.posted_by.is_none())
        .collect();
    let numbers: Vec<_> = of_his.iter().map(|record| record.number).collect();
    assert_eq!(numbers, comments.his);
    for record in &of_his {
        assert_eq!(record.removed_at, departed_at, "{record:?}");
        assert_eq!(record.removed_reason, None, "{record:?}");
    }
    let posts: Vec<_> = of_his.iter().map(|record| record.post.as_str()).collect();
    assert_eq!(posts[..8], ["problem 1"; 8]);
    assert_eq!(posts[8..], ["solution 1"; 8]);
    let hidden = of_his.iter().filter(|record| record.hidden_at.is_some());
    assert_eq!(hidden.count(), 2);
    assert_eq!(count(pool, "reports").await, 0);
    // Ana's on what stays, and none on a placeholder.
    let with_a_text = comments.left.iter().filter(|(_, text)| text.is_some());
    let voted: Vec<_> = with_a_text
        .map(|(number, _)| (*number, "Ana".to_owned()))
        .collect();
    assert_eq!(votes_on_comments(pool).await, voted);
    assert_eq!(count(pool, "members").await, 1);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn with_the_box_ticked_every_one_is_removed_and_the_replies_of_others_stay(pool: PgPool) {
    let comments = joses_comments_in_every_state(&pool).await;

    leave_removing_comments(&pool, &comments.jose).await;

    assert_every_one_is_removed(&pool, &comments).await;
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_operators_command_with_its_option_does_what_the_ticked_box_does(pool: PgPool) {
    let comments = joses_comments_in_every_state(&pool).await;

    leave_removing_comments_by_command(&pool, &comments.jose).await;

    assert_every_one_is_removed(&pool, &comments).await;
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn one_who_wrote_none_leaves_with_the_box_ticked_all_the_same(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let jose = logged_in_member(&pool, "José").await;
    let anas = with_comment(&pool, &ana, PROBLEM, "Uno").await;

    leave_removing_comments(&pool, &jose).await;

    assert_eq!(posters(&pool).await, [(anas, Some("Ana".to_owned()))]);
    assert_eq!(count(&pool, "removed_comments").await, 0);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn each_leave_is_listed_and_applied_again_after_a_restore_with_what_its_member_chose(
    pool: PgPool,
) {
    const TABLES: [&str; 4] = ["comments", "comment_votes", "removed_comments", "reports"];
    let comments = joses_comments_in_every_state(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;
    let betos_problem = with_problem(&pool, &beto, NewProblem::titled("Otro")).await;
    let betos_post = PostNumber::problem(betos_problem);
    let betos = with_comment(&pool, &beto, betos_post, "Once").await;
    let backup = back_up(&pool).await;
    leave_removing_comments(&pool, &comments.jose).await;
    leave_by_the_form(&pool, &beto).await;
    let after_the_leaves = rows_in(&pool, &TABLES).await;
    let saved = list_departures(&pool).await.unwrap();
    let lines: Vec<Vec<&str>> = saved
        .lines()
        .map(|line| line.split(' ').collect())
        .collect();
    let [joses_line, betos_line] = lines.as_slice() else {
        panic!("expected two departures, got {saved:?}");
    };
    assert_eq!(joses_line.len(), 3, "{saved}");
    assert_eq!(joses_line[0], comments.jose.member.id().to_string());
    assert_eq!(joses_line[2], "comments");
    assert_eq!(betos_line.len(), 2, "{saved}");
    restore(&pool, &backup).await;
    assert_ne!(rows_in(&pool, &TABLES).await, after_the_leaves);

    // The second run finds nobody back, and changes nothing more.
    for erased_again in [2, 0] {
        let reapplied = reapply_leaves(&pool, &block_list_key(), &saved)
            .await
            .unwrap();

        assert_eq!(
            (reapplied.listed, reapplied.erased_again),
            (2, erased_again)
        );
        assert_eq!(rows_in(&pool, &TABLES).await, after_the_leaves);
        assert_eq!(list_departures(&pool).await.unwrap(), saved);
    }
    assert!(posters(&pool).await.contains(&(betos, None)));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_line_written_before_the_choice_was_recorded_lets_the_comments_stay(pool: PgPool) {
    ana_and_two_posts(&pool).await;
    let jose = logged_in_member(&pool, "José").await;
    let his = with_comment(&pool, &jose, PROBLEM, "Uno").await;
    let line = format!("{} 2026-12-20T15:04:05.123456Z\n", jose.member.id());

    let reapplied = reapply_leaves(&pool, &block_list_key(), &line)
        .await
        .unwrap();

    assert_eq!(reapplied.erased_again, 1);
    assert_eq!(posters(&pool).await, [(his, None)]);
    assert_eq!(list_departures(&pool).await.unwrap(), line);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_reply_stored_as_its_comment_goes_with_a_leave_stays_under_a_placeholder(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let jose = logged_in_member(&pool, "José").await;
    let mut expected = Vec::new();
    for post in [PROBLEM, SOLUTION] {
        expected.push((with_comment(&pool, &jose, post, "Uno").await, None));
    }
    let [(under_problem, _), (under_solution, _)] = expected[..] else {
        panic!("two Comments were written");
    };
    let mut held = pool.begin().await.unwrap();
    lock_post(&mut held, PROBLEM).await;
    lock_post(&mut held, SOLUTION).await;

    // Whoever writes a Reply holds the Post, then the Comment above it, as is done here.
    tokio::join!(leave_removing_comments(&pool, &jose), async {
        until_a_statement_waits(&pool).await;
        for answered in [under_problem, under_solution] {
            lock_comment(&mut held, answered).await;
            let reply = insert_reply(&mut held, &ana, answered, "Dos").await;
            expected.push((reply, Some("Dos".to_owned())));
        }
        held.commit().await.unwrap();
    });

    let stored = stored_comments(&pool).await.into_iter();
    let stored: Vec<_> = stored.map(|row| (row.number, row.text)).collect();
    assert_eq!(stored, expected);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_leave_that_removes_them_takes_the_votes_in_the_order_of_their_key(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let jose = logged_in_member(&pool, "José").await;
    let anas = with_comment(&pool, &ana, PROBLEM, "Uno").await;
    let joses = with_comment(&pool, &jose, SOLUTION, "Dos").await;
    with_votes_on_comments(&pool, &[&jose], &[anas]).await;
    with_votes_on_comments(&pool, &[&ana], &[joses]).await;
    let mut held = pool.begin().await.unwrap();
    lock_votes_on_comment(&mut held, anas).await;

    // Were Ana leaving too, she would take his on hers and then hers on his, as is done here: were
    // his leave holding those on his own already, each would wait for the other.
    tokio::join!(leave_removing_comments(&pool, &jose), async {
        until_a_statement_waits(&pool).await;
        lock_votes_on_comment(&mut held, joses).await;
        held.commit().await.unwrap();
    });

    assert_eq!(count(&pool, "members").await, 1);
    assert_eq!(count(&pool, "comment_votes").await, 0);
}
