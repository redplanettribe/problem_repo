//! Reading a page of a **Post's** thread (spec #480, "The thread"; stories 1 to 6 and 8), through
//! the router on a freshly migrated Postgres per test. What is the same for both kinds of **Post**
//! is asked of both.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use axum::http::StatusCode;
use domain::problems::{PostKind, PostNumber};
use serde_json::{Value, json};
use sqlx::PgPool;
use time::macros::datetime;
use time::{Duration, OffsetDateTime};

use common::{
    LoggedIn, PROBLEM, SOLUTION, TestResponse, ana_and_two_posts, comment_edited_at, hide_problem,
    hide_solution, leave_by_command, logged_in_member, read_as, remove_comment_by_command,
    with_avatar_the_store_lacks, with_comment, with_comments_ago, with_reply, write_comment_hide,
};

const AVATAR: &str = "0123456789abcdef0123456789abcdef";

fn thread_uri(post: PostNumber) -> String {
    let posts = match post.kind {
        PostKind::Problem => "problems",
        PostKind::Solution => "solutions",
    };
    format!("/api/v1/{posts}/{}/comments", post.number)
}

/// What `reader` (nobody when `None`) reads of the page `page` of the thread of `post`.
async fn page_of(pool: &PgPool, post: PostNumber, page: u32, reader: Option<&LoggedIn>) -> Value {
    let uri = format!("{}?page={page}", thread_uri(post));
    let response = read_as(pool, &uri, reader).await;
    assert_eq!(response.status, StatusCode::OK);
    response.body
}

/// What anyone reads of the first page of the thread of `post`, which is where it opens.
async fn thread_of(pool: &PgPool, post: PostNumber) -> Value {
    let response = read_as(pool, &thread_uri(post), None).await;
    assert_eq!(response.status, StatusCode::OK);
    response.body
}

fn numbers_of(comments: &Value) -> Vec<i64> {
    let comments = comments.as_array().unwrap().iter();
    comments
        .map(|comment| comment["number"].as_i64().unwrap())
        .collect()
}

/// The number of each **Comment** directly under the **Post**, with those of its **Replies**.
fn numbers_in(thread: &Value) -> Vec<(i64, Vec<i64>)> {
    let comments = thread["comments"].as_array().unwrap().iter();
    numbers_of(&thread["comments"])
        .into_iter()
        .zip(comments.map(|comment| numbers_of(&comment["replies"])))
        .collect()
}

/// The page asked for, the total of pages and the count of **Comments**.
fn counts_in(thread: &Value) -> [i64; 3] {
    ["page", "totalPages", "commentCount"].map(|field| thread[field].as_i64().unwrap())
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn nobody_and_a_member_read_the_same_thread_oldest_first_with_replies_under_each(
    pool: PgPool,
) {
    let ana = ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;
    for post in [PROBLEM, SOLUTION] {
        let first = with_comment(&pool, &beto, post, "¿Desde cuándo?").await;
        let second = with_comment(&pool, &beto, post, "A mí también.").await;
        let to_the_second = with_reply(&pool, &ana, second, "¿Dónde?").await;
        let to_the_first = with_reply(&pool, &ana, first, "Desde mayo.").await;
        let to_a_reply = with_reply(&pool, &beto, to_the_first, "Gracias.").await;

        let thread = page_of(&pool, post, 1, None).await;

        assert_eq!(
            numbers_in(&thread),
            [
                (first, vec![to_the_first, to_a_reply]),
                (second, vec![to_the_second]),
            ]
        );
        assert_eq!(counts_in(&thread), [1, 1, 5]);
        for reader in [&ana, &beto] {
            assert_eq!(page_of(&pool, post, 1, Some(reader)).await, thread);
        }
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_comment_carries_who_posted_it_when_and_its_text_in_pieces(pool: PgPool) {
    ana_and_two_posts(&pool).await;
    let jose = logged_in_member(&pool, "José_Peña").await;
    with_avatar_the_store_lacks(&pool, &jose, AVATAR).await;
    let before = OffsetDateTime::now_utc() - Duration::seconds(1);
    let number = with_comment(&pool, &jose, PROBLEM, "Mira https://a.org.\n\nSirve.").await;

    let thread = thread_of(&pool, PROBLEM).await;

    let mut comment = thread["comments"][0].clone();
    let written_at = comment["writtenAt"].take();
    let written_at = OffsetDateTime::parse(
        written_at.as_str().unwrap(),
        &time::format_description::well_known::Rfc3339,
    )
    .unwrap();
    assert!(written_at > before && written_at <= OffsetDateTime::now_utc());
    assert_eq!(
        comment,
        json!({
            "kind": "comment",
            "number": number,
            "postedBy": { "username": "José_Peña", "usernameFolded": "jose_pena" },
            "avatarKey": AVATAR,
            "byThePoster": false,
            "writtenAt": null,
            "editedAt": null,
            "text": [
                { "kind": "plain", "text": "Mira " },
                { "kind": "link", "text": "https://a.org" },
                { "kind": "plain", "text": ".\n\nSirve." },
            ],
            "takesReplies": true,
            "replies": [],
        })
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_comment_and_a_reply_by_whoever_posted_the_post_say_so(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;
    for post in [PROBLEM, SOLUTION] {
        let by_ana = with_comment(&pool, &ana, post, "Sigue igual.").await;
        with_reply(&pool, &beto, by_ana, "¿Avisaste?").await;
        with_reply(&pool, &ana, by_ana, "Sí.").await;

        let comment = thread_of(&pool, post).await["comments"][0].clone();

        assert_eq!(comment["byThePoster"], true);
        assert_eq!(comment["replies"][0]["byThePoster"], false);
        assert_eq!(comment["replies"][1]["byThePoster"], true);
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_comment_posted_by_nobody_carries_no_name_even_under_a_post_by_nobody(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    with_avatar_the_store_lacks(&pool, &ana, AVATAR).await;
    for post in [PROBLEM, SOLUTION] {
        with_comment(&pool, &ana, post, "Sigue igual.").await;
    }
    leave_by_command(&pool, &ana).await;

    for post in [PROBLEM, SOLUTION] {
        let comment = thread_of(&pool, post).await["comments"][0].clone();

        assert_eq!(comment["postedBy"], Value::Null);
        assert_eq!(comment["avatarKey"], Value::Null);
        assert_eq!(comment["byThePoster"], false);
        assert_eq!(comment["text"][0]["text"], "Sigue igual.");
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn an_edited_comment_carries_the_date_of_its_last_edit(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let number = with_comment(&pool, &ana, PROBLEM, "Sigue igual.").await;
    comment_edited_at(&pool, number, datetime!(2027-01-02 03:04:05 UTC)).await;

    let comment = thread_of(&pool, PROBLEM).await["comments"][0].clone();

    assert_eq!(comment["editedAt"], "2027-01-02T03:04:05Z");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn twenty_comments_are_one_page_and_twenty_one_are_two(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    for post in [PROBLEM, SOLUTION] {
        let twenty = with_comments_ago(&pool, &ana, post, 20, Duration::ZERO).await;
        // Replies take no place, so these leave the thread at one page.
        for place in 1..=3 {
            with_reply(&pool, &ana, twenty[0], &format!("Respuesta {place}")).await;
        }

        let thread = thread_of(&pool, post).await;
        assert_eq!(numbers_of(&thread["comments"]), twenty);
        assert_eq!(counts_in(&thread), [1, 1, 23]);

        let last = with_comment(&pool, &ana, post, "Uno más.").await;

        let first_page = page_of(&pool, post, 1, None).await;
        assert_eq!(numbers_of(&first_page["comments"]), twenty);
        assert_eq!(counts_in(&first_page), [1, 2, 24]);
        let second_page = page_of(&pool, post, 2, None).await;
        assert_eq!(numbers_of(&second_page["comments"]), [last]);
        assert_eq!(counts_in(&second_page), [2, 2, 24]);
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_page_past_the_last_holds_nothing_and_says_which_the_last_is(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    with_comments_ago(&pool, &ana, PROBLEM, 21, Duration::ZERO).await;

    for page in [3, u32::MAX] {
        let past = page_of(&pool, PROBLEM, page, None).await;

        assert_eq!(past["comments"], json!([]));
        assert_eq!(counts_in(&past), [i64::from(page), 2, 21]);
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_post_with_no_comments_has_one_empty_page(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    // Under the other Post, whose number is the same.
    with_comment(&pool, &ana, SOLUTION, "¿Tiene mapa?").await;

    let thread = thread_of(&pool, PROBLEM).await;

    assert_eq!(thread["comments"], json!([]));
    assert_eq!(counts_in(&thread), [1, 1, 0]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_comment_with_100_replies_takes_no_more_hidden_ones_counted(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let full = with_comment(&pool, &ana, PROBLEM, "¿En qué cuadra?").await;
    let mut replies = Vec::new();
    for place in 1..=99 {
        replies.push(with_reply(&pool, &ana, full, &format!("Respuesta {place}")).await);
    }
    with_comment(&pool, &ana, PROBLEM, "Otra cosa.").await;
    assert_eq!(
        thread_of(&pool, PROBLEM).await["comments"][0]["takesReplies"],
        true
    );

    let hundredth = with_reply(&pool, &ana, full, "Respuesta 100").await;
    write_comment_hide(&pool, hundredth).await;

    let thread = thread_of(&pool, PROBLEM).await;
    assert_eq!(thread["comments"][0]["takesReplies"], false);
    assert_eq!(numbers_of(&thread["comments"][0]["replies"]), replies);
    assert_eq!(thread["comments"][1]["takesReplies"], true);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_hidden_comment_and_the_replies_under_it_are_left_out(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let hidden = with_comment(&pool, &ana, PROBLEM, "Oculto.").await;
    with_reply(&pool, &ana, hidden, "Bajo el oculto.").await;
    let shown = with_comment(&pool, &ana, PROBLEM, "A la vista.").await;
    let hidden_reply = with_reply(&pool, &ana, shown, "Respuesta oculta.").await;
    let shown_reply = with_reply(&pool, &ana, shown, "Respuesta a la vista.").await;
    write_comment_hide(&pool, hidden).await;
    write_comment_hide(&pool, hidden_reply).await;

    // Ana too, who posted every one of them.
    for reader in [None, Some(&ana)] {
        let thread = page_of(&pool, PROBLEM, 1, reader).await;

        assert_eq!(numbers_in(&thread), [(shown, vec![shown_reply])]);
        assert_eq!(counts_in(&thread), [1, 1, 2]);
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_removed_comment_with_a_reply_leaves_a_place_that_says_nothing_else(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;
    for post in [PROBLEM, SOLUTION] {
        let removed = with_comment(&pool, &ana, post, "Uno").await;
        let reply = with_reply(&pool, &beto, removed, "Dos").await;
        let with_none = with_comment(&pool, &ana, post, "Tres").await;
        let last = with_comment(&pool, &ana, post, "Cuatro").await;
        for number in [removed, with_none] {
            remove_comment_by_command(&pool, number).await.unwrap();
        }

        // Ana too, who wrote both, and Beto, whose Reply stays.
        for reader in [None, Some(&ana), Some(&beto)] {
            let thread = page_of(&pool, post, 1, reader).await;

            assert_eq!(
                numbers_in(&thread),
                [(removed, vec![reply]), (last, vec![])]
            );
            let mut place = thread["comments"][0].clone();
            assert_eq!(place["replies"].take()[0]["text"][0]["text"], "Dos");
            assert_eq!(
                place,
                json!({
                    "kind": "removed",
                    "number": removed,
                    "takesReplies": true,
                    "replies": null,
                })
            );
            // The Reply and the last one: the place is no Comment.
            assert_eq!(counts_in(&thread), [1, 1, 2]);
        }
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_placeholder_takes_one_of_the_20_places_and_is_no_comment(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let comments = with_comments_ago(&pool, &ana, PROBLEM, 21, Duration::ZERO).await;
    with_reply(&pool, &ana, comments[0], "Respuesta").await;

    remove_comment_by_command(&pool, comments[0]).await.unwrap();

    let first_page = thread_of(&pool, PROBLEM).await;
    assert_eq!(numbers_of(&first_page["comments"]), comments[..20]);
    assert_eq!(counts_in(&first_page), [1, 2, 21]);

    // One that leaves no placeholder leaves its place to the next.
    remove_comment_by_command(&pool, comments[1]).await.unwrap();

    let only_page = thread_of(&pool, PROBLEM).await;
    assert_eq!(numbers_of(&only_page["comments"]).last(), comments.last());
    assert_eq!(counts_in(&only_page), [1, 1, 20]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_placeholder_whose_replies_are_all_hidden_shows_nothing(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let removed = with_comment(&pool, &ana, PROBLEM, "Uno").await;
    let hidden = with_reply(&pool, &ana, removed, "Dos").await;
    let in_view = with_reply(&pool, &ana, removed, "Tres").await;
    remove_comment_by_command(&pool, removed).await.unwrap();
    write_comment_hide(&pool, hidden).await;
    assert_eq!(
        numbers_in(&thread_of(&pool, PROBLEM).await),
        [(removed, vec![in_view])]
    );

    write_comment_hide(&pool, in_view).await;

    let thread = thread_of(&pool, PROBLEM).await;
    assert_eq!(thread["comments"], json!([]));
    assert_eq!(counts_in(&thread), [1, 1, 0]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_placeholder_with_100_replies_takes_no_more(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let full = with_comment(&pool, &ana, PROBLEM, "Uno").await;
    for place in 1..=100 {
        with_reply(&pool, &ana, full, &format!("Respuesta {place}")).await;
    }

    remove_comment_by_command(&pool, full).await.unwrap();

    let place = thread_of(&pool, PROBLEM).await["comments"][0].clone();
    assert_eq!(place["kind"], "removed");
    assert_eq!(place["takesReplies"], false);
}

fn assert_not_found(response: &TestResponse, detail: &str) {
    assert_eq!(response.status, StatusCode::NOT_FOUND);
    assert_eq!(response.body["detail"], detail);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_thread_of_a_hidden_post_is_read_only_by_whoever_posted_it(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;
    let mut comments = Vec::new();
    for post in [PROBLEM, SOLUTION] {
        comments.push(with_comment(&pool, &beto, post, "A mí también.").await);
    }
    hide_problem(&pool, PROBLEM.number, "spam", None).await;
    hide_solution(&pool, SOLUTION.number, "spam", None).await;

    let details = ["no Problem has this number", "no Solution has this number"];
    for ((post, comment), detail) in [PROBLEM, SOLUTION].into_iter().zip(comments).zip(details) {
        let thread = page_of(&pool, post, 1, Some(&ana)).await;
        assert_eq!(numbers_in(&thread), [(comment, vec![])]);

        // Beto too, who wrote the Comment there.
        for reader in [None, Some(&beto)] {
            assert_not_found(&read_as(&pool, &thread_uri(post), reader).await, detail);
        }
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_thread_of_a_post_that_is_not_there_answers_404(pool: PgPool) {
    ana_and_two_posts(&pool).await;

    for number in ["2", "0", "01", "uno"] {
        for (posts, detail) in [
            ("problems", "no Problem has this number"),
            ("solutions", "no Solution has this number"),
        ] {
            let uri = format!("/api/v1/{posts}/{number}/comments");
            assert_not_found(&read_as(&pool, &uri, None).await, detail);
        }
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_page_that_is_no_page_number_answers_400(pool: PgPool) {
    ana_and_two_posts(&pool).await;

    for post in [PROBLEM, SOLUTION] {
        for page in ["0", "-1", "dos"] {
            let uri = format!("{}?page={page}", thread_uri(post));
            let response = read_as(&pool, &uri, None).await;
            assert_eq!(response.status, StatusCode::BAD_REQUEST, "{page}");
        }
    }
}
