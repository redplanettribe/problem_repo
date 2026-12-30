//! The **Operator's** two commands around the restore of a database backup, so that it brings no
//! erased **Comment** back (spec #480, "Commands"; ADRs 0017 and 0022; story 43):
//! `backend comment removals --since <date>` and `backend comment reapply-removals`; the four lists
//! of a restore together, in the order they are applied; and the hourly cleanup of the records of
//! **Removed** **Comments**. All are called through the functions the `api` crate re-exports, on a
//! freshly migrated Postgres per test.
//!
//! The lists of **Posts** are in `removals_after_a_restore.rs` and `solution_commands.rs`; what a
//! leave and the removal of a **Post** applied again do to **Comments**, each alone, in
//! `leaving_comments.rs` and `removing_posts_with_comments.rs`.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use api::{
    CommentRemovals, ReapplyLeavesError, ReapplyRemovalsError, ReapplySolutionRemovalsError,
    UnreadableCommentRemovals, comment_removals_since, list_comment_removals, list_departures,
    list_removals, list_solution_removals, reapply_comment_removals, reapply_leaves,
    reapply_removals, reapply_solution_removals,
};
use domain::problems::PostNumber;
use sqlx::PgPool;
use time::Duration;
use time::macros::datetime;

use common::{
    LoggedIn, NewProblem, PROBLEM, SOLUTION, ana_and_two_posts, back_up, block_list_key,
    comment_record_removed_at, comment_records, empty_store, hide_comment_by_command,
    leave_by_the_form, let_comments_age, logged_in_member, remove_comment_as,
    remove_comment_by_command, remove_comment_with_replies_by_command, remove_problem,
    remove_solution_as, restore, rows_in, stored_comments, with_comment, with_comment_report,
    with_problem, with_reply, with_votes_on_comments,
};

/// What `backend comment removals --since <since>` prints.
async fn removals(pool: &PgPool, since: &str) -> String {
    list_comment_removals(pool, comment_removals_since(since).unwrap())
        .await
        .unwrap()
}

/// What `backend comment reapply-removals` does with `list` on its standard input: how many
/// removals it listed and how many **Comments** were removed again.
async fn reapply(pool: &PgPool, list: &str) -> (usize, usize) {
    let list = CommentRemovals::read(list).unwrap();
    let reapplied = reapply_comment_removals(pool, &list).await.unwrap();
    (reapplied.listed, reapplied.removed_again)
}

/// The tables the removal of a **Comment** touches.
const TABLES: [&str; 4] = ["comments", "comment_votes", "removed_comments", "reports"];

/// The sequence that numbers the **Comments**.
const NUMBERS: &str = "comments_number_seq";

/// The day the list is asked from in the tests that apply it again: before any removal.
const LONG_AGO: &str = "2000-01-01";

/// The number of every row and whether it holds a text, which a placeholder does not.
async fn rows(pool: &PgPool) -> Vec<(i64, bool)> {
    let rows = stored_comments(pool).await.into_iter();
    rows.map(|row| (row.number, row.text.is_some())).collect()
}

/// Ana, who posted the two **Posts**, and Beto.
async fn ana_and_beto(pool: &PgPool) -> (LoggedIn, LoggedIn) {
    let ana = ana_and_two_posts(pool).await;
    (ana, logged_in_member(pool, "Beto").await)
}

// The list of removals.

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_list_holds_each_removal_since_the_date_with_a_maintainers_reason_and_none_before(
    pool: PgPool,
) {
    let (_, beto) = ana_and_beto(&pool).await;
    for (post, text) in [(PROBLEM, "Uno"), (SOLUTION, "Dos"), (PROBLEM, "Tres")] {
        with_comment(&pool, &beto, post, text).await;
    }
    remove_comment_as(&pool, &beto, 1).await.unwrap();
    remove_comment_by_command(&pool, 2).await.unwrap();
    remove_comment_as(&pool, &beto, 3).await.unwrap();
    comment_record_removed_at(&pool, 1, datetime!(2026-12-02 10:00:00 UTC)).await;
    comment_record_removed_at(&pool, 2, datetime!(2026-12-01 00:00:00.25 UTC)).await;
    comment_record_removed_at(&pool, 3, datetime!(2026-11-30 23:59:59 UTC)).await;

    assert_eq!(
        removals(&pool, "2026-12-01").await,
        "comment 2 2026-12-01T00:00:00.25Z spam\ncomment 1 2026-12-02T10:00:00Z\n"
    );
    assert_eq!(removals(&pool, "2026-12-03").await, "");
    assert!(comment_removals_since("01/12/2026").is_err());
}

// Applying it again to a restored backup.

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn reapplying_the_list_to_a_restored_backup_leaves_the_database_as_the_removals_did(
    pool: PgPool,
) {
    let (ana, beto) = ana_and_beto(&pool).await;
    // Removed over a Reply that stays, with every Reply, and as the last Reply of a placeholder
    // the backup holds already.
    let over_a_reply = with_comment(&pool, &beto, PROBLEM, "Uno").await;
    let stays = with_reply(&pool, &ana, over_a_reply, "Dos").await;
    let with_replies = with_comment(&pool, &beto, SOLUTION, "Tres").await;
    with_reply(&pool, &ana, with_replies, "Cuatro").await;
    let placeholder = with_comment(&pool, &beto, PROBLEM, "Cinco").await;
    let last_reply = with_reply(&pool, &ana, placeholder, "Seis").await;
    let untouched = with_comment(&pool, &ana, SOLUTION, "Siete").await;
    let voted = [over_a_reply, stays, with_replies, last_reply, untouched];
    with_votes_on_comments(&pool, &[&ana, &beto], &voted).await;
    hide_comment_by_command(&pool, with_replies).await.unwrap();
    for number in [over_a_reply, stays] {
        with_comment_report(&pool, number).await;
    }
    remove_comment_as(&pool, &beto, placeholder).await.unwrap();
    let backup = back_up(&pool).await;
    remove_comment_as(&pool, &beto, over_a_reply).await.unwrap();
    remove_comment_with_replies_by_command(&pool, with_replies)
        .await
        .unwrap();
    remove_comment_as(&pool, &ana, last_reply).await.unwrap();
    let after_the_removals = rows_in(&pool, &TABLES).await;
    let saved = removals(&pool, LONG_AGO).await;
    restore(&pool, &backup).await;
    assert_eq!(rows(&pool).await.len(), 7);

    // The one the backup records already is listed too, and skipped.
    assert_eq!(reapply(&pool, &saved).await, (5, 4));

    assert_eq!(
        rows(&pool).await,
        [(over_a_reply, false), (stays, true), (untouched, true)]
    );
    assert_eq!(rows_in(&pool, &TABLES).await, after_the_removals);

    let after_the_first = back_up(&pool).await;
    assert_eq!(reapply(&pool, &saved).await, (5, 0));
    let after_the_second = back_up(&pool).await;
    assert_eq!(rows_in(&pool, &TABLES).await, after_the_removals);
    assert_eq!(
        after_the_second.sequence(NUMBERS),
        after_the_first.sequence(NUMBERS)
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_number_the_backup_never_held_is_skipped_and_stays_taken(pool: PgPool) {
    let (_, beto) = ana_and_beto(&pool).await;
    with_comment(&pool, &beto, PROBLEM, "Uno").await;
    let backup = back_up(&pool).await;
    let second = with_comment(&pool, &beto, PROBLEM, "Dos").await;
    remove_comment_as(&pool, &beto, second).await.unwrap();
    let saved = removals(&pool, LONG_AGO).await;
    restore(&pool, &backup).await;

    assert_eq!(reapply(&pool, &saved).await, (1, 0));

    // Otherwise the next one would take the number, and the list, applied twice, would erase it.
    let next = with_comment(&pool, &beto, PROBLEM, "Tres").await;
    assert_eq!(next, second + 1);
    assert_eq!(reapply(&pool, &saved).await, (1, 0));
    assert_eq!(rows(&pool).await, [(1, true), (next, true)]);
}

#[test]
fn a_list_with_a_line_that_is_not_a_removal_of_a_comment_is_refused_whole() {
    for unreadable in [
        "comment",
        "comment 1",
        "comment 1 yesterday",
        "comment 01 2026-12-02T11:30:00Z",
        "comment 1 2026-12-02T11:30:00Z spamming",
        "comment 1 2026-12-02T11:30:00Z spam again",
        // A line of the list of Problems, of Solutions and of departures.
        "1 2026-12-02T11:30:00Z",
        "solution 1 2026-12-02T11:30:00Z spam",
        "0198c3a0-0000-7000-8000-000000000001 2026-12-02T11:30:00Z",
    ] {
        let list = format!("comment 2 2026-12-02T11:30:00Z\n\n{unreadable}\n");

        let refused = CommentRemovals::read(&list);

        assert_eq!(refused, Err(UnreadableCommentRemovals(3)), "{unreadable:?}");
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn an_empty_list_changes_nothing(pool: PgPool) {
    let (_, beto) = ana_and_beto(&pool).await;
    with_comment(&pool, &beto, PROBLEM, "Uno").await;

    assert_eq!(reapply(&pool, "\n").await, (0, 0));

    assert_eq!(with_comment(&pool, &beto, PROBLEM, "Dos").await, 2);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn no_other_command_reads_the_list_and_nothing_changes(pool: PgPool) {
    let (_, beto) = ana_and_beto(&pool).await;
    with_comment(&pool, &beto, PROBLEM, "Uno").await;
    let before = back_up(&pool).await;
    let tables = ["problems", "solutions", "comments", "members", "departures"];
    let list = "comment 1 2026-12-02T11:30:00Z\n";

    assert!(matches!(
        reapply_removals(&pool, list).await,
        Err(ReapplyRemovalsError::UnreadableLine(1))
    ));
    assert!(matches!(
        reapply_solution_removals(&pool, list).await,
        Err(ReapplySolutionRemovalsError::UnreadableLine(1))
    ));
    assert!(matches!(
        reapply_leaves(&pool, &block_list_key(), list).await,
        Err(ReapplyLeavesError::UnreadableLine(1))
    ));

    assert_eq!(rows_in(&pool, &tables).await, before.rows_in(&tables));
}

// The four lists together.

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_four_lists_in_their_order_leave_the_comments_as_they_were_before_the_restore(
    pool: PgPool,
) {
    const ALL: [&str; 4] = ["comments", "removed_comments", "removed_posts", "reports"];
    let (ana, beto) = ana_and_beto(&pool).await;
    let jose = logged_in_member(&pool, "José").await;
    let stays = with_problem(&pool, &ana, NewProblem::titled("Otro")).await;
    let stays = PostNumber::problem(stays);
    let mut numbers = Vec::new();
    for post in [PROBLEM, SOLUTION, stays] {
        let by_jose = with_comment(&pool, &jose, post, "Uno").await;
        let reply = with_reply(&pool, &beto, by_jose, "Dos").await;
        let removed = with_comment(&pool, &jose, post, "Tres").await;
        let under_removed = with_reply(&pool, &jose, removed, "Cuatro").await;
        with_comment_report(&pool, removed).await;
        numbers.push([by_jose, reply, removed, under_removed]);
    }
    let backup = back_up(&pool).await;
    // Under each, one by its Member and one by a maintainer, before a maintainer removes the
    // Problem for another reason and its poster the Solution.
    for [_, reply, removed, _] in &numbers {
        remove_comment_as(&pool, &jose, *removed).await.unwrap();
        remove_comment_by_command(&pool, *reply).await.unwrap();
    }
    leave_by_the_form(&pool, &jose).await;
    remove_problem(&pool, PROBLEM.number, "other")
        .await
        .unwrap();
    remove_solution_as(&pool, &ana, SOLUTION.number).await;
    let before_the_restore = rows_in(&pool, &ALL).await;
    let since = comment_removals_since(LONG_AGO).unwrap();
    let departures = list_departures(&pool).await.unwrap();
    let comments = removals(&pool, LONG_AGO).await;
    let problems = list_removals(&pool, since).await.unwrap();
    let solutions = list_solution_removals(&pool, since).await.unwrap();
    restore(&pool, &backup).await;
    assert_eq!(rows(&pool).await.len(), 12);

    reapply_leaves(&pool, &block_list_key(), &departures)
        .await
        .unwrap();
    // Two under each Post, and the two more that went with each of the two Removed.
    assert_eq!(reapply(&pool, &comments).await, (10, 10));
    reapply_removals(&pool, &problems).await.unwrap();
    reapply_solution_removals(&pool, &solutions).await.unwrap();

    assert_eq!(rows_in(&pool, &ALL).await, before_the_restore);
    let [by_jose, _, removed, under_removed] = numbers[2];
    let stored = stored_comments(&pool).await;
    let left: Vec<_> = stored
        .iter()
        .map(|row| (row.number, row.posted_by.as_deref()))
        .collect();
    assert_eq!(
        left,
        [(by_jose, None), (removed, None), (under_removed, None)]
    );
}

// The hourly cleanup.

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_cleanup_forgets_who_posted_a_removed_comment_24_hours_after_it_was_written(
    pool: PgPool,
) {
    let (_, beto) = ana_and_beto(&pool).await;
    let older = with_comment(&pool, &beto, PROBLEM, "Uno").await;
    let_comments_age(&pool, Duration::minutes(2)).await;
    let newer = with_comment(&pool, &beto, SOLUTION, "Dos").await;
    for number in [older, newer] {
        remove_comment_as(&pool, &beto, number).await.unwrap();
    }
    let there = with_comment(&pool, &beto, PROBLEM, "Tres").await;
    let_comments_age(&pool, Duration::hours(24) - Duration::MINUTE).await;
    let mut expected = comment_records(&pool).await;
    assert!(expected.iter().all(|record| record.posted_by.is_some()));

    api::clean_up(&pool, &empty_store(), &block_list_key())
        .await
        .unwrap();

    expected[0].posted_by = None;
    assert_eq!(comment_records(&pool).await, expected);

    // The second passes the day too; one still there keeps its poster however old it is.
    let_comments_age(&pool, Duration::minutes(2)).await;
    api::clean_up(&pool, &empty_store(), &block_list_key())
        .await
        .unwrap();
    let records = comment_records(&pool).await;
    assert!(records.iter().all(|record| record.posted_by.is_none()));
    let stored = stored_comments(&pool).await;
    assert_eq!(
        (stored[0].number, stored[0].posted_by.as_deref()),
        (there, Some("Beto"))
    );
}
