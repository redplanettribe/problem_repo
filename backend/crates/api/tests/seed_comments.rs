//! The dev seed's sample **Comments** (spec #480, "Local stack and docs"; story 47), on a freshly
//! migrated Postgres per test: a thread under a **Problem** and one under a **Solution** in every
//! state, a thread longer than a page, a **Comment** with 100 **Replies**, each text as the site
//! would store it, and that seeding again changes nothing. Read from the rows: no route answers a
//! thread yet.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use std::collections::BTreeSet;

use axum::http::{Method, StatusCode};
use domain::comments::{CommentText, TextPiece, text_pieces};
use sqlx::PgPool;
use time::OffsetDateTime;

use common::{seeded_vecina, send};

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

/// Every row about a **Comment**, whole: those there and the records of the removed ones.
async fn whole_rows(pool: &PgPool) -> Vec<String> {
    sqlx::query_scalar(
        "SELECT to_jsonb(c)::text FROM comments AS c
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

/// The rows directly under `post` that are in the state asked for: **Hidden** or a placeholder,
/// with a **Reply** in view or with none.
fn in_state<'a>(
    rows: &'a [Row],
    post: &str,
    placeholder: bool,
    reply_in_view: bool,
) -> Vec<&'a Row> {
    rows.iter()
        .filter(|row| row.post == post && row.replies_to.is_none())
        .filter(|row| {
            if placeholder {
                row.text.is_none()
            } else {
                row.hidden
            }
        })
        .filter(|row| {
            replies_of(rows, row.number)
                .iter()
                .any(|reply| !reply.hidden)
                == reply_in_view
        })
        .collect()
}

#[sqlx::test(
    migrator = "api::MIGRATOR",
    fixtures(path = "../../../seeds", scripts("dev"))
)]
async fn the_dev_seed_shows_every_state_of_a_comment_under_a_post_of_each_kind(pool: PgPool) {
    let rows = rows(&pool).await;

    for post in ["problem 1", "solution 2"] {
        assert!(!in_state(&rows, post, false, true).is_empty(), "{post}");
        assert!(!in_state(&rows, post, false, false).is_empty(), "{post}");
        assert!(!in_state(&rows, post, true, true).is_empty(), "{post}");
        let nothing_in_view = in_state(&rows, post, true, false);
        assert!(!nothing_in_view.is_empty(), "{post}");
        for placeholder in nothing_in_view {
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
async fn vecina_sees_hidden_comments_of_her_own_and_the_line_in_place_of_anothers(pool: PgPool) {
    let rows = rows(&pool).await;
    let posters = |post, reply_in_view| -> Vec<Option<&str>> {
        in_state(&rows, post, false, reply_in_view)
            .iter()
            .map(|row| row.posted_by.as_deref())
            .collect()
    };

    assert_eq!(posters("problem 1", true), [Some("vecina")]);
    assert_eq!(posters("problem 1", false), [Some("vecina")]);
    assert_eq!(posters("solution 2", true), [Some("tendera")]);
    assert_eq!(posters("solution 2", false), [Some("tendera")]);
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
async fn seeding_again_changes_no_comment_and_the_next_one_takes_a_fresh_number(pool: PgPool) {
    let before = whole_rows(&pool).await;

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
