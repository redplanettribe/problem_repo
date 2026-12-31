//! The dev seed's sample **Comments** (spec #480, "Local stack and docs"; story 47), on a freshly
//! migrated Postgres per test: a thread under a **Problem** and one under a **Solution** in every
//! state, a thread longer than a page, a **Comment** with 100 **Replies**, each text as the site
//! would store it, and that seeding again changes nothing. Read from the rows,
//! which hold more than any reader is shown. The **Votes** on them (spec #516, "Local stack";
//! story 25) are read through the thread, in its default order.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use std::collections::BTreeSet;

use axum::http::{Method, StatusCode};
use domain::comments::{CommentText, TextPiece, text_pieces};
use domain::problems::PostNumber;
use serde_json::Value;
use sqlx::PgPool;
use time::OffsetDateTime;

use common::{
    LoggedIn, read_as, remove_comment_by_command, seeded_vecina, send, thread_uri, votes_in,
    votes_on_comments,
};

/// The dev seed, run again below to show that it is idempotent.
const DEV_SEED: &str = include_str!("../../../seeds/dev.sql");

/// The most **Comments** directly under a **Post** that one page of its thread holds.
const PAGE: usize = 20;

/// A row of `comments`: a **Comment**, a **Reply** or a placeholder.
#[derive(Debug, sqlx::FromRow)]
struct Row {
    number: i64,
    /// Its **Post**, as `problem 1` or `solution 2`.
    post: String,
    /// The number of the **Comment** a **Reply** hangs under.
    replies_to: Option<i64>,
    /// Null on a placeholder.
    text: Option<String>,
    /// The **Username** of who posted it.
    posted_by: Option<String>,
    /// Whether that is also who posted its **Post**.
    by_the_posts_poster: bool,
    written_at: Option<OffsetDateTime>,
    edited: bool,
    hidden: bool,
    hidden_with_comment: bool,
}

/// Every row of `comments`, by number.
async fn rows(pool: &PgPool) -> Vec<Row> {
    sqlx::query_as(
        "SELECT c.number,
                CASE WHEN p.id IS NULL THEN 'solution ' || s.number
                     ELSE 'problem ' || p.number END AS post,
                above.number AS replies_to, c.text, m.username AS posted_by,
                coalesce(c.posted_by = coalesce(p.posted_by, s.posted_by), false)
                    AS by_the_posts_poster,
                c.written_at, c.edited_at IS NOT NULL AS edited,
                c.hidden_at IS NOT NULL AS hidden, c.hidden_with_comment
         FROM comments AS c
         LEFT JOIN problems AS p ON p.id = c.problem_id
         LEFT JOIN solutions AS s ON s.id = c.solution_id
         LEFT JOIN comments AS above ON above.id = c.replies_to
         LEFT JOIN members AS m ON m.id = c.posted_by
         ORDER BY c.number",
    )
    .fetch_all(pool)
    .await
    .unwrap()
}

/// Every row about a **Comment**, whole: those there, their **Votes** and the records of the removed
/// ones.
async fn whole_rows(pool: &PgPool) -> Vec<String> {
    sqlx::query_scalar(
        "SELECT to_jsonb(c)::text FROM comments AS c
         UNION ALL SELECT to_jsonb(v)::text FROM comment_votes AS v
         UNION ALL SELECT to_jsonb(r)::text FROM removed_comments AS r
         ORDER BY 1",
    )
    .fetch_all(pool)
    .await
    .unwrap()
}

/// The **Replies** of the row numbered `number`.
fn replies_of(rows: &[Row], number: i64) -> Vec<&Row> {
    rows.iter()
        .filter(|row| row.replies_to == Some(number))
        .collect()
}

/// Whether a **Reply** that is not **Hidden** hangs under `row`.
fn has_a_reply_in_view(rows: &[Row], row: &Row) -> bool {
    replies_of(rows, row.number)
        .iter()
        .any(|reply| !reply.hidden)
}

/// The **Hidden** **Comments** directly under `post`: those with a **Reply** in view, then those
/// with none.
fn hidden_under<'a>(rows: &'a [Row], post: &str) -> (Vec<&'a Row>, Vec<&'a Row>) {
    rows.iter()
        .filter(|row| row.post == post && row.replies_to.is_none() && row.hidden)
        .partition(|row| has_a_reply_in_view(rows, row))
}

/// The placeholders under `post`, parted in the same way.
fn placeholders_under<'a>(rows: &'a [Row], post: &str) -> (Vec<&'a Row>, Vec<&'a Row>) {
    rows.iter()
        .filter(|row| row.post == post && row.text.is_none())
        .partition(|row| has_a_reply_in_view(rows, row))
}

#[sqlx::test(
    migrator = "api::MIGRATOR",
    fixtures(path = "../../../seeds", scripts("dev"))
)]
async fn the_dev_seed_shows_every_state_of_a_comment_under_a_post_of_each_kind(pool: PgPool) {
    let rows = rows(&pool).await;

    for post in ["problem 1", "solution 2"] {
        let (hidden_with_a_reply, hidden_with_none) = hidden_under(&rows, post);
        assert!(!hidden_with_a_reply.is_empty(), "{post}");
        assert!(!hidden_with_none.is_empty(), "{post}");

        let (with_a_reply, with_none_in_view) = placeholders_under(&rows, post);
        assert!(!with_a_reply.is_empty(), "{post}");
        assert!(!with_none_in_view.is_empty(), "{post}");
        for placeholder in with_none_in_view {
            assert!(!replies_of(&rows, placeholder.number).is_empty(), "{post}");
        }

        let there: Vec<&Row> = rows
            .iter()
            .filter(|row| row.post == post && row.text.is_some() && !row.hidden)
            .collect();
        assert!(there.iter().any(|row| row.posted_by.is_none()), "{post}");
        assert!(there.iter().any(|row| row.edited), "{post}");
        assert!(there.iter().any(|row| row.by_the_posts_poster), "{post}");
        assert!(
            there.iter().any(|row| {
                text_pieces(row.text.as_deref().unwrap())
                    .iter()
                    .any(|piece| matches!(piece, TextPiece::Link(_)))
            }),
            "{post}"
        );
        assert!(
            rows.iter().filter(|row| row.post == post).count() <= PAGE,
            "{post}: every state is on the first page"
        );
    }
}

#[sqlx::test(
    migrator = "api::MIGRATOR",
    fixtures(path = "../../../seeds", scripts("dev"))
)]
async fn the_hidden_comments_under_problem_1_are_vecinas_and_under_solution_2_tenderas(
    pool: PgPool,
) {
    let rows = rows(&pool).await;

    for (post, poster) in [("problem 1", "vecina"), ("solution 2", "tendera")] {
        let (with_a_reply, with_none) = hidden_under(&rows, post);
        for hidden in with_a_reply.iter().chain(&with_none) {
            assert_eq!(hidden.posted_by.as_deref(), Some(poster), "{post}");
        }
    }
    // One Reply was Hidden with the Comment above it; the others for a reason of their own.
    let hidden_together = rows.iter().filter(|row| row.hidden_with_comment).count();
    assert_eq!(hidden_together, 1);
}

#[sqlx::test(
    migrator = "api::MIGRATOR",
    fixtures(path = "../../../seeds", scripts("dev"))
)]
async fn one_seeded_thread_is_longer_than_a_page_and_one_comment_has_100_replies(pool: PgPool) {
    let rows = rows(&pool).await;

    let long = rows
        .iter()
        .filter(|row| row.post == "problem 4" && row.replies_to.is_none())
        .count();
    assert_eq!(long, PAGE + 3);

    let full: Vec<&Row> = rows
        .iter()
        .filter(|row| replies_of(&rows, row.number).len() == 100)
        .collect();
    assert_eq!(full.len(), 1);
    assert_eq!(full[0].post, "problem 11");
}

#[sqlx::test(
    migrator = "api::MIGRATOR",
    fixtures(path = "../../../seeds", scripts("dev"))
)]
async fn every_seeded_comment_is_one_the_site_would_have_stored(pool: PgPool) {
    let rows = rows(&pool).await;

    let mut written = BTreeSet::new();
    let mut last_written_at = OffsetDateTime::UNIX_EPOCH;
    for row in &rows {
        if let Some(text) = &row.text {
            assert_eq!(CommentText::new(text).unwrap().as_str(), text);
            let place = (&row.posted_by, &row.post, row.replies_to, text);
            assert!(written.insert(place), "repeated: {row:?}");

            // Numbers are given in the order of writing.
            let written_at = row.written_at.unwrap();
            assert!(written_at > last_written_at, "{row:?}");
            last_written_at = written_at;
        }
        if let Some(number) = row.replies_to {
            let above = rows.iter().find(|above| above.number == number).unwrap();
            assert_eq!(above.post, row.post);
            assert_eq!(above.replies_to, None, "{row:?}");
            assert!(above.number < row.number, "{row:?}");
        }
    }
}

#[sqlx::test(
    migrator = "api::MIGRATOR",
    fixtures(path = "../../../seeds", scripts("dev"))
)]
async fn every_seeded_placeholder_has_the_record_its_removal_leaves(pool: PgPool) {
    let placeholders: Vec<(i64, String)> = rows(&pool)
        .await
        .into_iter()
        .filter(|row| row.text.is_none())
        .map(|row| (row.number, row.post))
        .collect();

    let records: Vec<(i64, String)> = sqlx::query_as(
        "SELECT number, post_kind || ' ' || post_number FROM removed_comments ORDER BY number",
    )
    .fetch_all(&pool)
    .await
    .unwrap();

    assert_eq!(records, placeholders);
}

#[sqlx::test(
    migrator = "api::MIGRATOR",
    fixtures(path = "../../../seeds", scripts("dev"))
)]
async fn seeding_again_changes_no_comment_and_no_vote_and_the_next_one_takes_a_fresh_number(
    pool: PgPool,
) {
    let before = whole_rows(&pool).await;
    assert!(!votes_on_comments(&pool).await.is_empty());

    sqlx::raw_sql(DEV_SEED).execute(&pool).await.unwrap();

    assert_eq!(whole_rows(&pool).await, before);
    let last = rows(&pool).await.last().unwrap().number;
    let next: i64 = sqlx::query_scalar("SELECT nextval('comments_number_seq')")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(next, last + 1);
}

#[sqlx::test(
    migrator = "api::MIGRATOR",
    fixtures(path = "../../../seeds", scripts("dev"))
)]
async fn seeding_again_does_not_bring_back_the_thread_of_a_removed_solution(pool: PgPool) {
    let vecina = seeded_vecina(&pool).await;
    let uri = "/api/v1/solutions/2/remove";
    let removed = send(&pool, Method::POST, uri, Some(&vecina.cookie)).await;
    assert_eq!(removed.status, StatusCode::SEE_OTHER);

    sqlx::raw_sql(DEV_SEED).execute(&pool).await.unwrap();

    let posts: BTreeSet<String> = rows(&pool).await.into_iter().map(|row| row.post).collect();
    let left = ["problem 1", "problem 11", "problem 4"].map(str::to_owned);
    assert_eq!(posts, BTreeSet::from(left));
}

/// What `reader` (nobody when `None`) reads of the page `page` of the thread of `post`, in its
/// default order.
async fn page_of(pool: &PgPool, post: PostNumber, page: u32, reader: Option<&LoggedIn>) -> Value {
    let uri = format!("{}?page={page}", thread_uri(post));
    let response = read_as(pool, &uri, reader).await;
    assert_eq!(response.status, StatusCode::OK);
    response.body
}

#[sqlx::test(
    migrator = "api::MIGRATOR",
    fixtures(path = "../../../seeds", scripts("dev"))
)]
async fn the_thread_of_problem_1_reads_in_another_order_than_written_with_a_tie_and_a_reply_above_its_comment(
    pool: PgPool,
) {
    let vecina = seeded_vecina(&pool).await;

    let thread = page_of(&pool, PostNumber::problem(1), 1, Some(&vecina)).await;

    assert_eq!(
        votes_in(&thread),
        [
            // Written last, and the most voted. She holds a Vote on it and on the Reply 2.
            (14, Some(3), true),
            // Tied, so oldest first.
            (5, Some(2), false),
            (6, Some(2), false),
            // The Reply 2 has more than the Comment above it, and does not move it.
            (1, Some(1), false),
            (2, Some(3), true),
            (3, Some(0), false),
            (4, Some(0), false),
            // Her own Hidden ones and the places of the removed ones, which tell no count.
            (7, None, false),
            (8, Some(0), false),
            (9, None, false),
            (10, None, false),
            (11, Some(0), false),
            (12, None, false),
            (13, None, false),
        ]
    );
}

#[sqlx::test(
    migrator = "api::MIGRATOR",
    fixtures(path = "../../../seeds", scripts("dev"))
)]
async fn a_hidden_comment_under_solution_2_holds_votes_that_its_place_does_not_tell(pool: PgPool) {
    let held = votes_on_comments(&pool).await;
    let on_the_hidden = held.iter().filter(|(number, _)| *number == 19).count();
    assert_eq!(on_the_hidden, 2);

    let thread = page_of(&pool, PostNumber::solution(2), 1, None).await;

    // 19 has the most, and its line stands among the places with none.
    assert_eq!(
        votes_in(&thread),
        [
            (18, Some(1), false),
            (15, Some(0), false),
            (16, Some(0), false),
            (17, Some(0), false),
            (19, None, false),
            (20, Some(0), false),
            (23, None, false),
            (24, Some(0), false),
        ]
    );
}

#[sqlx::test(
    migrator = "api::MIGRATOR",
    fixtures(path = "../../../seeds", scripts("dev"))
)]
async fn the_thread_longer_than_a_page_keeps_its_pages_with_most_comments_at_0(pool: PgPool) {
    let mut read = Vec::new();
    for page in [1, 2] {
        let thread = page_of(&pool, PostNumber::problem(4), page, None).await;
        assert_eq!(thread["totalPages"], 2);
        read.push(votes_in(&thread));
    }

    let numbers = |page: &[(i64, Option<i64>, bool)]| -> Vec<i64> {
        page.iter().map(|(number, ..)| *number).collect()
    };
    assert_eq!(numbers(&read[0]), (27..=46).collect::<Vec<_>>());
    assert_eq!(numbers(&read[1]), [47, 48, 49]);
    let voted: Vec<_> = read
        .concat()
        .into_iter()
        .filter(|(_, votes, _)| *votes != Some(0))
        .collect();
    assert_eq!(voted, [(27, Some(2), false), (28, Some(1), false)]);
}

#[sqlx::test(
    migrator = "api::MIGRATOR",
    fixtures(path = "../../../seeds", scripts("dev"))
)]
async fn every_seeded_vote_on_a_comment_is_one_the_site_would_have_taken(pool: PgPool) {
    let cast_when_nobody_could: Vec<i64> = sqlx::query_scalar(
        "SELECT number FROM comment_votes JOIN comments ON comments.id = comment_id
         WHERE text IS NULL OR cast_at <= written_at OR cast_at >= hidden_at",
    )
    .fetch_all(&pool)
    .await
    .unwrap();

    assert_eq!(cast_when_nobody_could, Vec::<i64>::new());
}

#[sqlx::test(
    migrator = "api::MIGRATOR",
    fixtures(path = "../../../seeds", scripts("dev"))
)]
async fn seeding_again_puts_no_vote_on_a_sample_comment_removed_since(pool: PgPool) {
    let vecina = seeded_vecina(&pool).await;
    // 1, which has Replies, leaves a placeholder.
    remove_comment_by_command(&pool, 1).await.unwrap();
    let before = votes_on_comments(&pool).await;

    sqlx::raw_sql(DEV_SEED).execute(&pool).await.unwrap();

    assert_eq!(votes_on_comments(&pool).await, before);
    let thread = page_of(&pool, PostNumber::problem(1), 1, Some(&vecina)).await;
    assert!(votes_in(&thread).contains(&(1, None, false)));
}
