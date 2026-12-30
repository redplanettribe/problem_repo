//! What **Removing** a **Post** does to the **Comments** under it (ADR 0022; spec #480, "Removing"),
//! on a freshly migrated Postgres per test: they are erased with it, whoever posted them, and each
//! leaves its record, which the caps on commenting go on counting. What is the same for both kinds
//! of **Post** is asked of both.
//!
//! The removal itself is in `removing.rs` and `removing_solutions.rs`, that of one **Comment** in
//! `removing_comments.rs`.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use api::{SolutionToRemove, remove_solution_by_number};
use domain::comments::application::{CommentingState, NotWritten, SentTo, WriteCommentError};
use domain::problems::{CapReached, PostKind, PostNumber, Wait};
use sqlx::PgPool;
use time::Duration;

use common::{
    CommentRecordRow, LoggedIn, NewProblem, NewReport, NewSolution, PROBLEM, SOLUTION,
    ana_and_two_posts, assert_sent_to, back_up, comment_hides, comment_records,
    commenting_state_of, count, hide_comment_by_command, leave_by_the_form, let_comments_age,
    lock_post, lock_votes_on_comment, logged_in_member, remove_comment_as, remove_problem,
    remove_problem_as, remove_solution_as, restore, rows_in, stored_comments,
    until_a_statement_waits, until_statements_wait, voted_comments, with_comment,
    with_comment_report, with_comments_ago, with_problem, with_reply, with_report, with_solution,
    with_votes_on_comments, write_comment_as,
};

const BOTH: [PostNumber; 2] = [PROBLEM, SOLUTION];

/// `poster` presses "Sí, eliminar" on their `post`.
async fn remove_as(pool: &PgPool, poster: &LoggedIn, post: PostNumber) {
    let (removed, home) = match post.kind {
        PostKind::Problem => (
            remove_problem_as(pool, poster, post.number).await,
            "/?aviso=problema-eliminado",
        ),
        PostKind::Solution => (
            remove_solution_as(pool, poster, post.number).await,
            "/?aviso=solucion-eliminada",
        ),
    };
    assert_sent_to(&removed, home);
}

/// What the maintainer's command that removes `post` as spam runs.
async fn remove_by_command(pool: &PgPool, post: PostNumber) {
    match post.kind {
        PostKind::Problem => {
            remove_problem(pool, post.number, "spam").await.unwrap();
        }
        PostKind::Solution => {
            let solution = SolutionToRemove::read(&post.number.to_string(), "spam").unwrap();
            remove_solution_by_number(pool, &common::empty_store(), &solution)
                .await
                .unwrap();
        }
    }
}

/// `post` as the tables of **Comments** are read.
fn named(post: PostNumber) -> String {
    let kind = match post.kind {
        PostKind::Problem => "problem",
        PostKind::Solution => "solution",
    };
    format!("{kind} {}", post.number)
}

/// The numbers and the posters of `records`.
fn posters(records: &[CommentRecordRow]) -> Vec<(i64, Option<&str>)> {
    let records = records.iter();
    records
        .map(|record| (record.number, record.posted_by.as_deref()))
        .collect()
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn every_comment_goes_with_its_post_and_each_leaves_one_record(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;
    let mut under_each = Vec::new();
    for post in BOTH {
        let comment = with_comment(&pool, &beto, post, "Uno").await;
        let reply = with_reply(&pool, &ana, comment, "Dos").await;
        let hidden = with_comment(&pool, &beto, post, "Tres").await;
        let hidden_reply = with_reply(&pool, &beto, comment, "Cuatro").await;
        let placeholder = with_comment(&pool, &beto, post, "Cinco").await;
        let under_placeholder = with_reply(&pool, &ana, placeholder, "Seis").await;
        for number in [hidden, hidden_reply] {
            hide_comment_by_command(&pool, number).await.unwrap();
        }
        remove_comment_as(&pool, &beto, placeholder).await.unwrap();
        under_each.push([
            comment,
            reply,
            hidden,
            hidden_reply,
            placeholder,
            under_placeholder,
        ]);
    }
    let hides = comment_hides(&pool).await;
    let earlier: Vec<_> = comment_records(&pool).await;
    assert_eq!(earlier.len(), 2);

    // The Solution first: the Comments under the Problem are of the other kind, and stay.
    remove_as(&pool, &ana, SOLUTION).await;
    let left = stored_comments(&pool).await;
    assert_eq!(
        left.iter().map(|row| row.number).collect::<Vec<_>>(),
        under_each[0]
    );
    remove_as(&pool, &ana, PROBLEM).await;

    assert_eq!(stored_comments(&pool).await, []);
    let records = comment_records(&pool).await;
    assert_eq!(
        records
            .iter()
            .map(|record| record.number)
            .collect::<Vec<_>>(),
        under_each.concat()
    );
    for (record, hide) in records.iter().zip(&hides) {
        assert_eq!(record.removed_reason, None);
        assert_eq!(
            (record.hidden_at, record.hidden_reason.as_deref()),
            (hide.hidden_at, hide.hidden_reason.as_deref())
        );
    }
    for (post, records) in BOTH.into_iter().zip(records.chunks(6)) {
        assert!(records.iter().all(|record| record.post == named(post)));
        let names: Vec<_> = records.iter().map(|one| one.posted_by.as_deref()).collect();
        let (ana, beto) = (Some("Ana"), Some("Beto"));
        assert_eq!(names, [beto, ana, beto, beto, beto, ana]);
        // The placeholder's is the one it left when its Comment was Removed.
        assert!(earlier.contains(&records[4]));
        assert!(records[0].removed_at > records[4].removed_at);
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_maintainers_removal_takes_them_too_and_each_record_holds_its_reason(pool: PgPool) {
    ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;
    for post in BOTH {
        let comment = with_comment(&pool, &beto, post, "Uno").await;
        with_reply(&pool, &beto, comment, "Dos").await;
    }

    for post in BOTH {
        remove_by_command(&pool, post).await;
    }

    assert_eq!(stored_comments(&pool).await, []);
    let records = comment_records(&pool).await;
    let beto = Some("Beto");
    assert_eq!(
        posters(&records),
        [(1, beto), (2, beto), (3, beto), (4, beto)]
    );
    for record in records {
        assert_eq!(record.removed_reason.as_deref(), Some("spam"));
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn one_older_than_a_day_and_one_by_nobody_are_recorded_with_nobody(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;
    let jose = logged_in_member(&pool, "José").await;
    for post in BOTH {
        with_comment(&pool, &beto, post, "Uno").await;
    }
    let_comments_age(&pool, Duration::hours(25)).await;
    for post in BOTH {
        with_comment(&pool, &jose, post, "Dos").await;
    }
    leave_by_the_form(&pool, &jose).await;

    for post in BOTH {
        remove_as(&pool, &ana, post).await;
    }

    let records = comment_records(&pool).await;
    assert_eq!(
        posters(&records),
        [(1, None), (2, None), (3, None), (4, None)]
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn their_reports_go_and_those_about_another_post_stay(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let mut comments = Vec::new();
    for post in BOTH {
        let comment = with_comment(&pool, &ana, post, "Uno").await;
        with_comment_report(&pool, comment).await;
        with_report(&pool, post, NewReport::for_reason("spam")).await;
        comments.push(comment);
    }

    remove_as(&pool, &ana, PROBLEM).await;
    assert_eq!(count(&pool, "reports").await, 2);
    remove_as(&pool, &ana, SOLUTION).await;
    assert_eq!(count(&pool, "reports").await, 0);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_votes_on_them_go_and_those_under_another_post_stay(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;
    let mut under_each = Vec::new();
    for post in BOTH {
        let comment = with_comment(&pool, &beto, post, "Uno").await;
        let reply = with_reply(&pool, &ana, comment, "Dos").await;
        with_votes_on_comments(&pool, &[&ana, &beto], &[comment, reply]).await;
        under_each.push([comment, reply]);
    }

    remove_as(&pool, &ana, SOLUTION).await;
    assert_eq!(voted_comments(&pool).await, under_each[0]);
    remove_by_command(&pool, PROBLEM).await;
    assert_eq!(count(&pool, "comment_votes").await, 0);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_caps_still_count_those_that_went_with_a_post(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;
    // The ten of a first day, with a Reply and a Hidden one among them.
    let under_the_problem = with_comments_ago(&pool, &beto, PROBLEM, 4, Duration::hours(2)).await;
    with_comments_ago(&pool, &beto, SOLUTION, 5, Duration::hours(2)).await;
    hide_comment_by_command(&pool, under_the_problem[0])
        .await
        .unwrap();
    with_reply(&pool, &beto, under_the_problem[1], "Respuesta").await;
    let reached = CapReached::FirstDay(Wait::Hours(22));
    assert_eq!(
        commenting_state_of(&pool, &beto).await,
        CommentingState::CapReached(reached)
    );
    let other = with_problem(&pool, &ana, NewProblem::titled("Otro")).await;

    for post in BOTH {
        remove_as(&pool, &ana, post).await;
    }

    assert_eq!(count(&pool, "comments").await, 0);
    assert_eq!(
        commenting_state_of(&pool, &beto).await,
        CommentingState::CapReached(reached)
    );
    let eleventh = SentTo::Post(PostNumber::problem(other));
    assert_eq!(
        write_comment_as(&pool, &beto, eleventh, "Once").await,
        Err(WriteCommentError::NotWritten(NotWritten::CapReached(
            reached
        )))
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_removal_applied_again_after_a_restore_takes_them_again(pool: PgPool) {
    const TABLES: [&str; 4] = [
        "comments",
        "comment_votes",
        "removed_comments",
        "removed_posts",
    ];
    let ana = ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;
    for post in BOTH {
        let comment = with_comment(&pool, &beto, post, "Uno").await;
        let reply = with_reply(&pool, &ana, comment, "Dos").await;
        with_votes_on_comments(&pool, &[&ana, &beto], &[comment, reply]).await;
    }
    let backup = back_up(&pool).await;
    remove_as(&pool, &ana, SOLUTION).await;
    remove_by_command(&pool, PROBLEM).await;
    let after_the_removals = rows_in(&pool, &TABLES).await;
    let since = api::problem_removals_since("2000-01-01").unwrap();
    let problems = api::list_removals(&pool, since).await.unwrap();
    let solutions = api::list_solution_removals(&pool, since).await.unwrap();
    restore(&pool, &backup).await;
    assert_eq!(count(&pool, "comments").await, 4);

    api::reapply_removals(&pool, &problems).await.unwrap();
    api::reapply_solution_removals(&pool, &solutions)
        .await
        .unwrap();

    // With the date and the reason of the Post's removal, as they were.
    assert_eq!(rows_in(&pool, &TABLES).await, after_the_removals);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_removal_waits_for_who_its_records_name_before_it_holds_the_post(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;
    for post in BOTH {
        with_comment(&pool, &beto, post, "Uno").await;
    }
    let problem = with_problem(&pool, &ana, NewProblem::titled("Otro")).await;
    let other = NewSolution::named("Otra").at_path("minka-ec/otra");
    let solution = with_solution(&pool, &ana, other, problem).await;
    for (post, named) in [
        (PROBLEM, &beto),
        (SOLUTION, &beto),
        // Nobody commented under these, so the record of each names its poster alone.
        (PostNumber::problem(problem), &ana),
        (PostNumber::solution(solution), &ana),
    ] {
        let mut held = pool.begin().await.unwrap();
        sqlx::query("SELECT FROM members WHERE id = $1 FOR UPDATE")
            .bind(named.member.id().as_uuid())
            .execute(&mut *held)
            .await
            .unwrap();

        // Who leaves holds their own row and then takes the Posts, as is done here: were the
        // removal holding the Post already, each would wait for the other.
        tokio::join!(remove_by_command(&pool, post), async {
            until_a_statement_waits(&pool).await;
            lock_post(&mut held, post).await;
            held.commit().await.unwrap();
        });
    }

    assert_eq!(count(&pool, "comments").await, 0);
    assert_eq!(count(&pool, "removed_posts").await, 4);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn two_members_who_commented_under_each_others_posts_remove_them_at_once(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;
    let betos = with_problem(&pool, &beto, NewProblem::titled("Otro")).await;
    let betos = PostNumber::problem(betos);
    with_comment(&pool, &beto, PROBLEM, "Uno").await;
    with_comment(&pool, &ana, betos, "Dos").await;
    let mut held = pool.begin().await.unwrap();
    for post in [PROBLEM, betos] {
        lock_post(&mut held, post).await;
    }

    // Each holds its own Member by the time it waits for its Post, and its record will name the
    // other's.
    tokio::join!(
        remove_as(&pool, &ana, PROBLEM),
        remove_as(&pool, &beto, betos),
        async {
            until_statements_wait(&pool, 2).await;
            held.commit().await.unwrap();
        },
    );

    assert_eq!(
        posters(&comment_records(&pool).await),
        [(1, Some("Beto")), (2, Some("Ana"))]
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_removal_takes_the_votes_on_them_in_the_order_of_their_key(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let first = with_comment(&pool, &ana, PROBLEM, "Uno").await;
    let second = with_comment(&pool, &ana, PROBLEM, "Dos").await;
    // Stored in the other order, the one a table read from its start would give.
    with_votes_on_comments(&pool, &[&ana], &[second, first]).await;
    let mut held = pool.begin().await.unwrap();
    lock_votes_on_comment(&mut held, first).await;

    // Whoever leaves with Votes on both takes the first and then the second, as is done here: were
    // the removal holding the second already, each would wait for the other.
    tokio::join!(remove_by_command(&pool, PROBLEM), async {
        until_a_statement_waits(&pool).await;
        lock_votes_on_comment(&mut held, second).await;
        held.commit().await.unwrap();
    });

    assert_eq!(count(&pool, "comment_votes").await, 0);
}
