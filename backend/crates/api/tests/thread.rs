//! Reading a page of a **Post's** thread (spec #480, "The thread"; stories 1 to 6 and 8), with the
//! count of **Votes** on each **Comment** and the two orders it reads in (spec #516, "The pill" and
//! "The order of the thread"; stories 10 to 15 and 20), through the router on a freshly migrated Postgres per test. What is the same for both kinds of **Post** is
//! asked of both.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use axum::http::StatusCode;
use domain::problems::PostNumber;
use serde_json::{Value, json};
use sqlx::PgPool;
use time::macros::datetime;
use time::{Duration, OffsetDateTime};

use common::{
    LoggedIn, PROBLEM, SOLUTION, TestResponse, ana_and_two_posts, block,
    consent_to_the_notice_in_force, consent_to_the_older_notice, end_first_day_of,
    hide_comment_by_command, hide_problem, hide_solution, leave_by_command, logged_in_member,
    read_as, remove_comment_by_command, thread_uri, unhide_comment_by_command, unhide_problem,
    unhide_solution, with_avatar_the_store_lacks, with_comment, with_comment_edited_at,
    with_comments_ago, with_reply, with_votes_on_comments,
};

const AVATAR: &str = "0123456789abcdef0123456789abcdef";

/// What `reader` (nobody when `None`) reads of the page `page` of the thread of `post`.
async fn page_of(pool: &PgPool, post: PostNumber, page: u32, reader: Option<&LoggedIn>) -> Value {
    let uri = format!("{}?page={page}", thread_uri(post));
    let response = read_as(pool, &uri, reader).await;
    assert_eq!(response.status, StatusCode::OK);
    response.body
}

/// What `reader` reads of the page `page` of the thread of `post`, asked for in `order`.
async fn page_in_order(
    pool: &PgPool,
    post: PostNumber,
    order: &str,
    page: u32,
    reader: Option<&LoggedIn>,
) -> Value {
    let uri = format!("{}?orden={order}&page={page}", thread_uri(post));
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

/// Makes `thread` say what it says to nobody of what is its reader's alone: whether they may write, and
/// which **Comments** they posted.
fn forget_what_is_the_readers(thread: &mut Value) {
    thread["commenting"] = Value::Null;
    for comment in thread["comments"].as_array_mut().unwrap() {
        comment["postedByMe"] = false.into();
        for reply in comment["replies"].as_array_mut().unwrap() {
            reply["postedByMe"] = false.into();
        }
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn nobody_and_a_member_read_the_same_thread_with_replies_under_each(pool: PgPool) {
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
            let mut read = page_of(&pool, post, 1, Some(reader)).await;
            forget_what_is_the_readers(&mut read);
            assert_eq!(read, thread);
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
            "postedByMe": false,
            "writtenAt": null,
            "editedAt": null,
            "hidden": false,
            "votes": 0,
            "votedByMe": false,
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
async fn a_comment_and_a_reply_say_whether_the_reader_posted_them(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;
    for post in [PROBLEM, SOLUTION] {
        let by_ana = with_comment(&pool, &ana, post, "Sigue igual.").await;
        with_reply(&pool, &beto, by_ana, "¿Avisaste?").await;

        for (reader, expected) in [
            (None, [false, false]),
            (Some(&ana), [true, false]),
            (Some(&beto), [false, true]),
        ] {
            let comment = page_of(&pool, post, 1, reader).await["comments"][0].clone();
            let told = [&comment, &comment["replies"][0]].map(|told| told["postedByMe"] == true);
            assert_eq!(told, expected);
        }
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
    with_comment_edited_at(
        &pool,
        &ana,
        number,
        "Ya no.",
        datetime!(2027-01-02 03:04:05 UTC),
    )
    .await;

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
    hide_comment_by_command(&pool, hundredth).await.unwrap();

    let thread = thread_of(&pool, PROBLEM).await;
    assert_eq!(thread["comments"][0]["takesReplies"], false);
    assert_eq!(numbers_of(&thread["comments"][0]["replies"]), replies);
    assert_eq!(thread["comments"][1]["takesReplies"], true);
}

/// The number of each **Comment** and **Reply** of `thread`, in the order they are read, with its count
/// of **Votes**, null where none is told, and whether the reader holds one. The line in the place of a
/// **Comment** has neither field, which reads as null and false.
fn votes_in(thread: &Value) -> Vec<(i64, Option<i64>, bool)> {
    let told = |comment: &Value| {
        (
            comment["number"].as_i64().unwrap(),
            comment["votes"].as_i64(),
            comment["votedByMe"] == true,
        )
    };
    let places = thread["comments"].as_array().unwrap().iter();
    places
        .flat_map(|place| {
            let replies = place["replies"].as_array().unwrap().iter();
            std::iter::once(told(place)).chain(replies.map(told))
        })
        .collect()
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_comment_and_a_reply_carry_their_count_of_votes_and_whether_the_reader_holds_one(
    pool: PgPool,
) {
    let ana = ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;
    let carla = logged_in_member(&pool, "Carla").await;
    for post in [PROBLEM, SOLUTION] {
        let comment = with_comment(&pool, &ana, post, "Uno").await;
        let reply = with_reply(&pool, &ana, comment, "Dos").await;
        let with_none = with_comment(&pool, &ana, post, "Tres").await;
        with_votes_on_comments(&pool, &[&ana, &beto], &[comment]).await;
        with_votes_on_comments(&pool, &[&beto], &[reply]).await;

        for (reader, held) in [
            (None, [false, false]),
            (Some(&carla), [false, false]),
            (Some(&ana), [true, false]),
            (Some(&beto), [true, true]),
        ] {
            let thread = page_of(&pool, post, 1, reader).await;

            assert_eq!(
                votes_in(&thread),
                [
                    (comment, Some(2), held[0]),
                    (reply, Some(1), held[1]),
                    (with_none, Some(0), false),
                ]
            );
        }
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_blocked_members_votes_still_count(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;
    let comment = with_comment(&pool, &ana, PROBLEM, "Uno").await;
    with_votes_on_comments(&pool, &[&beto], &[comment]).await;

    block(&pool, &beto, "spam").await;

    let thread = thread_of(&pool, PROBLEM).await;
    assert_eq!(votes_in(&thread), [(comment, Some(1), false)]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_hidden_comment_tells_nobody_its_votes_until_it_is_shown_again(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;
    for post in [PROBLEM, SOLUTION] {
        let comment = with_comment(&pool, &beto, post, "Uno").await;
        let in_view = with_reply(&pool, &ana, comment, "Dos").await;
        let hidden_reply = with_reply(&pool, &beto, comment, "Tres").await;
        with_votes_on_comments(&pool, &[&ana, &beto], &[comment, in_view, hidden_reply]).await;
        let before = page_of(&pool, post, 1, Some(&beto)).await;
        for number in [comment, hidden_reply] {
            hide_comment_by_command(&pool, number).await.unwrap();
        }

        let to_nobody = page_of(&pool, post, 1, None).await;
        assert_eq!(
            votes_in(&to_nobody),
            [(comment, None, false), (in_view, Some(2), false)]
        );
        // Beto wrote both and voted for them, and is not told that either.
        let to_beto = page_of(&pool, post, 1, Some(&beto)).await;
        assert_eq!(
            votes_in(&to_beto),
            [
                (comment, None, false),
                (in_view, Some(2), true),
                (hidden_reply, None, false),
            ]
        );
        assert_eq!(to_beto["comments"][0]["votes"], Value::Null);

        for number in [comment, hidden_reply] {
            unhide_comment_by_command(&pool, number).await.unwrap();
        }
        assert_eq!(page_of(&pool, post, 1, Some(&beto)).await, before);
        assert_eq!(
            votes_in(&before),
            [comment, in_view, hidden_reply].map(|number| (number, Some(2), true))
        );
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_reply_under_a_placeholder_carries_its_count_of_votes(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let removed = with_comment(&pool, &ana, PROBLEM, "Uno").await;
    let reply = with_reply(&pool, &ana, removed, "Dos").await;
    with_votes_on_comments(&pool, &[&ana], &[removed, reply]).await;

    remove_comment_by_command(&pool, removed).await.unwrap();

    let thread = page_of(&pool, PROBLEM, 1, Some(&ana)).await;
    assert_eq!(
        votes_in(&thread),
        [(removed, None, false), (reply, Some(1), true)]
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_thread_of_a_hidden_post_tells_its_poster_no_votes_until_it_is_shown_again(
    pool: PgPool,
) {
    let ana = ana_and_two_posts(&pool).await;
    for post in [PROBLEM, SOLUTION] {
        let comment = with_comment(&pool, &ana, post, "Uno").await;
        let reply = with_reply(&pool, &ana, comment, "Dos").await;
        with_votes_on_comments(&pool, &[&ana], &[comment, reply]).await;
    }
    let read = async || {
        [
            page_of(&pool, PROBLEM, 1, Some(&ana)).await,
            page_of(&pool, SOLUTION, 1, Some(&ana)).await,
        ]
    };
    // Without the numbers, which differ between the two threads.
    let told_in = |thread: &Value| -> Vec<_> {
        let told = votes_in(thread).into_iter();
        told.map(|(_, votes, held)| (votes, held)).collect()
    };
    let before = read().await;
    for thread in &before {
        assert_eq!(told_in(thread), [(Some(1), true), (Some(1), true)]);
    }
    hide_problem(&pool, PROBLEM.number, "spam", None).await;
    hide_solution(&pool, SOLUTION.number, "spam", None).await;

    for thread in read().await {
        assert_eq!(told_in(&thread), [(None, false), (None, false)]);
    }

    unhide_problem(&pool, PROBLEM.number).await;
    unhide_solution(&pool, SOLUTION.number).await;
    assert_eq!(read().await, before);
}

// The two orders.

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_thread_reads_most_voted_first_a_tie_oldest_first_or_newest_first(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;
    for post in [PROBLEM, SOLUTION] {
        let written = with_comments_ago(&pool, &ana, post, 5, Duration::ZERO).await;
        let [none, one, two, also_one, also_none] = written[..] else {
            panic!("five were written");
        };
        with_votes_on_comments(&pool, &[&ana], &[also_one, one, two]).await;
        with_votes_on_comments(&pool, &[&beto], &[two]).await;

        for reader in [None, Some(&ana), Some(&beto)] {
            let by_votes = page_of(&pool, post, 1, reader).await;
            assert_eq!(
                numbers_of(&by_votes["comments"]),
                [two, one, also_one, none, also_none]
            );
            assert_eq!(by_votes["order"], "votos");

            let newest = page_in_order(&pool, post, "recientes", 1, reader).await;
            assert_eq!(
                numbers_of(&newest["comments"]),
                [also_none, also_one, two, one, none]
            );
            assert_eq!(newest["order"], "recientes");
        }
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn an_order_that_is_none_reads_as_the_default_and_so_does_its_own_name(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    for post in [PROBLEM, SOLUTION] {
        let written = with_comments_ago(&pool, &ana, post, 2, Duration::ZERO).await;
        with_votes_on_comments(&pool, &[&ana], &written[1..]).await;
        let default = thread_of(&pool, post).await;

        for order in ["votos", "", "antiguos", "Recientes", "%FF"] {
            let read = page_in_order(&pool, post, order, 1, None).await;
            assert_eq!(read, default, "{order}");
        }
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn replies_read_oldest_first_in_both_orders_and_their_votes_move_nothing(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;
    for post in [PROBLEM, SOLUTION] {
        let first = with_comment(&pool, &ana, post, "Uno").await;
        let second = with_comment(&pool, &ana, post, "Dos").await;
        let third = with_comment(&pool, &ana, post, "Tres").await;
        let older = with_reply(&pool, &ana, third, "Cuatro").await;
        let newer = with_reply(&pool, &ana, third, "Cinco").await;
        with_votes_on_comments(&pool, &[&ana, &beto], &[newer]).await;
        with_votes_on_comments(&pool, &[&ana], &[second]).await;

        assert_eq!(
            numbers_in(&thread_of(&pool, post).await),
            [
                (second, vec![]),
                (first, vec![]),
                (third, vec![older, newer])
            ]
        );
        assert_eq!(
            numbers_in(&page_in_order(&pool, post, "recientes", 1, None).await),
            [
                (third, vec![older, newer]),
                (second, vec![]),
                (first, vec![])
            ]
        );
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_hidden_comment_is_ordered_as_having_no_votes_until_it_is_shown_again(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;
    for post in [PROBLEM, SOLUTION] {
        let none = with_comment(&pool, &ana, post, "Uno").await;
        let hidden = with_comment(&pool, &beto, post, "Dos").await;
        with_reply(&pool, &ana, hidden, "Tres").await;
        let one = with_comment(&pool, &ana, post, "Cuatro").await;
        with_votes_on_comments(&pool, &[&ana, &beto], &[hidden]).await;
        with_votes_on_comments(&pool, &[&ana], &[one]).await;
        let read_by = async |reader| {
            let thread = page_of(&pool, post, 1, reader).await;
            numbers_of(&thread["comments"])
        };

        hide_comment_by_command(&pool, hidden).await.unwrap();
        // Beto too, who reads it in full in the same place.
        for reader in [None, Some(&ana), Some(&beto)] {
            assert_eq!(read_by(reader).await, [one, none, hidden]);
        }

        unhide_comment_by_command(&pool, hidden).await.unwrap();
        assert_eq!(read_by(None).await, [hidden, one, none]);
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_thread_of_a_hidden_post_keeps_its_order_for_its_poster(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let mut expected = Vec::new();
    for post in [PROBLEM, SOLUTION] {
        let none = with_comment(&pool, &ana, post, "Uno").await;
        let one = with_comment(&pool, &ana, post, "Dos").await;
        with_votes_on_comments(&pool, &[&ana], &[one]).await;
        expected.push((post, [one, none]));
    }
    hide_problem(&pool, PROBLEM.number, "spam", None).await;
    hide_solution(&pool, SOLUTION.number, "spam", None).await;

    for (post, numbers) in expected {
        let thread = page_of(&pool, post, 1, Some(&ana)).await;
        assert_eq!(numbers_of(&thread["comments"]), numbers);
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_placeholder_is_ordered_as_having_no_votes(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let none = with_comment(&pool, &ana, PROBLEM, "Uno").await;
    let removed = with_comment(&pool, &ana, PROBLEM, "Dos").await;
    let reply = with_reply(&pool, &ana, removed, "Tres").await;
    let one = with_comment(&pool, &ana, PROBLEM, "Cuatro").await;
    with_votes_on_comments(&pool, &[&ana], &[removed, reply, one]).await;

    remove_comment_by_command(&pool, removed).await.unwrap();

    let thread = thread_of(&pool, PROBLEM).await;
    assert_eq!(numbers_of(&thread["comments"]), [one, none, removed]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn each_order_is_paged_by_20_places_and_says_which_page_is_the_last(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    for post in [PROBLEM, SOLUTION] {
        let mut by_votes = with_comments_ago(&pool, &ana, post, 20, Duration::ZERO).await;
        for order in ["votos", "recientes"] {
            let only_page = page_in_order(&pool, post, order, 1, None).await;
            assert_eq!(numbers_of(&only_page["comments"]).len(), 20);
            assert_eq!(counts_in(&only_page), [1, 1, 20]);
        }

        let last = with_comment(&pool, &ana, post, "Uno más.").await;
        let newest: Vec<_> = [last]
            .into_iter()
            .chain(by_votes.iter().rev().copied())
            .collect();
        with_votes_on_comments(&pool, &[&ana], &[last]).await;
        by_votes.insert(0, last);

        for (order, expected) in [("votos", by_votes), ("recientes", newest)] {
            let first_page = page_in_order(&pool, post, order, 1, None).await;
            assert_eq!(numbers_of(&first_page["comments"]), expected[..20]);
            assert_eq!(counts_in(&first_page), [1, 2, 21]);
            let second_page = page_in_order(&pool, post, order, 2, None).await;
            assert_eq!(numbers_of(&second_page["comments"]), expected[20..]);
            assert_eq!(counts_in(&second_page), [2, 2, 21]);
            let past = page_in_order(&pool, post, order, 3, None).await;
            assert_eq!(past["comments"], json!([]));
            assert_eq!(counts_in(&past), [3, 2, 21]);
            assert_eq!(past["order"], order);
        }
    }
}

/// A place of a thread: what stands there, its number and its **Replies**, each with whether it is
/// marked **Hidden**.
type Place<'a> = (&'a str, i64, Vec<(i64, bool)>);

/// Each place of `thread` directly under the **Post**, by its `kind`, or `hidden` for a **Comment**
/// marked so.
fn places_in(thread: &Value) -> Vec<Place<'_>> {
    let places = thread["comments"].as_array().unwrap().iter();
    places
        .map(|place| {
            let kind = if place["hidden"] == true {
                "hidden"
            } else {
                place["kind"].as_str().unwrap()
            };
            let replies = place["replies"].as_array().unwrap().iter();
            let replies = replies.map(|reply| {
                let number = reply["number"].as_i64().unwrap();
                (number, reply["hidden"].as_bool().unwrap())
            });
            (kind, place["number"].as_i64().unwrap(), replies.collect())
        })
        .collect()
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn each_reader_sees_of_a_hidden_or_removed_comment_what_is_theirs_to_see(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;
    let carla = logged_in_member(&pool, "Carla").await;
    let dora = logged_in_member(&pool, "Dora").await;
    for post in [PROBLEM, SOLUTION] {
        // Every Comment is Beto's, and every Reply Carla's.
        let hidden = with_comment(&pool, &beto, post, "Uno").await;
        let in_view = with_reply(&pool, &carla, hidden, "Bajo el uno").await;
        let hidden_alone = with_comment(&pool, &beto, post, "Dos").await;
        let over_a_hidden_one = with_comment(&pool, &beto, post, "Tres").await;
        let hidden_reply = with_reply(&pool, &carla, over_a_hidden_one, "Bajo el tres").await;
        let removed = with_comment(&pool, &beto, post, "Cuatro").await;
        let under_the_removed = with_reply(&pool, &carla, removed, "Bajo el cuatro").await;
        let removed_over_a_hidden_one = with_comment(&pool, &beto, post, "Cinco").await;
        let last_hidden = with_reply(&pool, &carla, removed_over_a_hidden_one, "Bajo el 5").await;
        for number in [removed, removed_over_a_hidden_one] {
            remove_comment_by_command(&pool, number).await.unwrap();
        }
        for number in [
            hidden,
            hidden_alone,
            over_a_hidden_one,
            hidden_reply,
            last_hidden,
        ] {
            hide_comment_by_command(&pool, number).await.unwrap();
        }

        let to_everyone_else = vec![
            ("unavailable", hidden, vec![(in_view, false)]),
            ("removed", removed, vec![(under_the_removed, false)]),
        ];
        let to_beto = vec![
            ("hidden", hidden, vec![(in_view, false)]),
            ("hidden", hidden_alone, vec![]),
            ("hidden", over_a_hidden_one, vec![]),
            ("removed", removed, vec![(under_the_removed, false)]),
        ];
        let to_carla = vec![
            ("unavailable", hidden, vec![(in_view, false)]),
            ("unavailable", over_a_hidden_one, vec![(hidden_reply, true)]),
            ("removed", removed, vec![(under_the_removed, false)]),
            (
                "removed",
                removed_over_a_hidden_one,
                vec![(last_hidden, true)],
            ),
        ];
        for (reader, expected) in [
            (None, &to_everyone_else),
            (Some(&dora), &to_everyone_else),
            // Whoever posted the Post is a reader like any other.
            (Some(&ana), &to_everyone_else),
            (Some(&beto), &to_beto),
            (Some(&carla), &to_carla),
        ] {
            let thread = page_of(&pool, post, 1, reader).await;

            assert_eq!(places_in(&thread), *expected);
            // The two Replies in view, to everyone alike.
            assert_eq!(counts_in(&thread), [1, 1, 2]);
        }
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_place_of_a_hidden_comment_says_nothing_else_of_it_but_to_its_own_member(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;
    let hidden = with_comment(&pool, &beto, PROBLEM, "Llamen a Marco").await;
    with_reply(&pool, &ana, hidden, "¿Quién es?").await;
    hide_comment_by_command(&pool, hidden).await.unwrap();

    let mut place = thread_of(&pool, PROBLEM).await["comments"][0].clone();
    assert_eq!(place["replies"].take()[0]["hidden"], false);
    assert_eq!(
        place,
        json!({ "kind": "unavailable", "number": hidden, "replies": null })
    );

    let own = page_of(&pool, PROBLEM, 1, Some(&beto)).await["comments"][0].clone();
    assert_eq!(own["hidden"], true);
    assert_eq!(own["postedBy"]["username"], "Beto");
    assert_eq!(own["text"][0]["text"], "Llamen a Marco");
    // Nobody writes under it until it is shown again.
    assert_eq!(own["takesReplies"], false);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_hidden_comment_posted_by_nobody_is_read_by_nobody(pool: PgPool) {
    ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;
    let hidden = with_comment(&pool, &beto, PROBLEM, "Uno").await;
    let reply = with_reply(&pool, &beto, hidden, "Dos").await;
    let hidden_reply = with_reply(&pool, &beto, hidden, "Tres").await;
    for number in [hidden, hidden_reply] {
        hide_comment_by_command(&pool, number).await.unwrap();
    }
    leave_by_command(&pool, &beto).await;

    let thread = thread_of(&pool, PROBLEM).await;

    let expected = [("unavailable", hidden, vec![(reply, false)])];
    assert_eq!(places_in(&thread), expected);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn under_a_placeholder_a_reply_is_taken_only_through_one_that_is_not_hidden(pool: PgPool) {
    ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;
    let removed = with_comment(&pool, &beto, PROBLEM, "Uno").await;
    let hidden = with_reply(&pool, &beto, removed, "Dos").await;
    let in_view = with_reply(&pool, &beto, removed, "Tres").await;
    remove_comment_by_command(&pool, removed).await.unwrap();
    let takes_replies = async || {
        page_of(&pool, PROBLEM, 1, Some(&beto)).await["comments"][0]["takesReplies"].clone()
    };

    hide_comment_by_command(&pool, hidden).await.unwrap();
    assert_eq!(takes_replies().await, true);

    hide_comment_by_command(&pool, in_view).await.unwrap();
    assert_eq!(takes_replies().await, false);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_page_differs_by_reader_where_a_hidden_comment_takes_a_place_for_one(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;
    for post in [PROBLEM, SOLUTION] {
        let hidden = with_comment(&pool, &beto, post, "Uno").await;
        let others = with_comments_ago(&pool, &ana, post, 20, Duration::ZERO).await;
        hide_comment_by_command(&pool, hidden).await.unwrap();

        for reader in [None, Some(&ana)] {
            let only_page = page_of(&pool, post, 1, reader).await;
            assert_eq!(numbers_of(&only_page["comments"]), others);
            assert_eq!(counts_in(&only_page), [1, 1, 20]);
        }
        let first_page = page_of(&pool, post, 1, Some(&beto)).await;
        assert_eq!(numbers_of(&first_page["comments"])[0], hidden);
        assert_eq!(numbers_of(&first_page["comments"])[1..], others[..19]);
        assert_eq!(counts_in(&first_page), [1, 2, 20]);
        let second_page = page_of(&pool, post, 2, Some(&beto)).await;
        assert_eq!(numbers_of(&second_page["comments"]), others[19..]);

        // With a Reply in view it takes the place for everyone.
        unhide_comment_by_command(&pool, hidden).await.unwrap();
        with_reply(&pool, &ana, hidden, "Respuesta").await;
        hide_comment_by_command(&pool, hidden).await.unwrap();
        let first_page = page_of(&pool, post, 1, None).await;
        assert_eq!(numbers_of(&first_page["comments"])[0], hidden);
        assert_eq!(counts_in(&first_page), [1, 2, 21]);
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
    hide_comment_by_command(&pool, hidden).await.unwrap();
    assert_eq!(
        numbers_in(&thread_of(&pool, PROBLEM).await),
        [(removed, vec![in_view])]
    );

    hide_comment_by_command(&pool, in_view).await.unwrap();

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

// Whether the reader may write.

/// Whether `reader` may write a **Comment**, as the thread of each **Post** says, the same in both.
async fn commenting_for(pool: &PgPool, reader: Option<&LoggedIn>) -> Value {
    let [under_the_problem, under_the_solution] = [
        page_of(pool, PROBLEM, 1, reader).await["commenting"].clone(),
        page_of(pool, SOLUTION, 1, reader).await["commenting"].clone(),
    ];
    assert_eq!(under_the_problem, under_the_solution);
    under_the_problem
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_thread_says_whether_its_reader_may_write_and_nothing_to_nobody(pool: PgPool) {
    ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;
    let carla = logged_in_member(&pool, "Carla").await;
    let open = json!({ "refusal": null, "wait": null });

    assert_eq!(commenting_for(&pool, None).await, Value::Null);
    assert_eq!(commenting_for(&pool, Some(&beto)).await, open);

    // As many as a minute takes, which the thread never says.
    with_comment(&pool, &beto, PROBLEM, "Uno").await;
    with_comment(&pool, &beto, PROBLEM, "Dos").await;
    assert_eq!(commenting_for(&pool, Some(&beto)).await, open);

    with_comments_ago(&pool, &beto, PROBLEM, 8, Duration::hours(2)).await;
    assert_eq!(
        commenting_for(&pool, Some(&beto)).await,
        json!({ "refusal": "firstDay", "wait": { "hours": 22 } })
    );
    assert_eq!(commenting_for(&pool, Some(&carla)).await, open);

    end_first_day_of(&pool, &beto).await;
    assert_eq!(commenting_for(&pool, Some(&beto)).await, open);
    with_comments_ago(&pool, &beto, SOLUTION, 40, Duration::hours(2)).await;
    assert_eq!(
        commenting_for(&pool, Some(&beto)).await,
        json!({ "refusal": "perDay", "wait": { "hours": 22 } })
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_thread_is_closed_for_every_member_by_a_cap_of_the_site_and_for_a_blocked_one_first(
    pool: PgPool,
) {
    let ana = ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;
    let carla = logged_in_member(&pool, "Carla").await;
    with_comments_ago(&pool, &ana, PROBLEM, 600, Duration::hours(3)).await;
    block(&pool, &carla, "spam").await;

    assert_eq!(
        commenting_for(&pool, Some(&beto)).await,
        json!({ "refusal": "siteWide", "wait": { "hours": 21 } })
    );
    assert_eq!(
        commenting_for(&pool, Some(&carla)).await,
        json!({ "refusal": "blocked", "wait": null })
    );
    assert_eq!(commenting_for(&pool, None).await, Value::Null);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_thread_tells_a_member_on_an_older_consent_so_until_they_accept(pool: PgPool) {
    // She posted both Posts, whose pages she still reads on an older consent.
    let ana = ana_and_two_posts(&pool).await;
    with_comment(&pool, &ana, PROBLEM, "Uno").await;
    let before = page_of(&pool, PROBLEM, 1, Some(&ana)).await;

    consent_to_the_older_notice(&pool, &ana).await;
    assert_eq!(
        commenting_for(&pool, Some(&ana)).await,
        json!({ "refusal": "consentNotCurrent", "wait": null })
    );
    let meanwhile = page_of(&pool, PROBLEM, 1, Some(&ana)).await;
    assert_eq!(meanwhile["comments"], before["comments"]);

    consent_to_the_notice_in_force(&pool, &ana).await;
    assert_eq!(
        commenting_for(&pool, Some(&ana)).await,
        json!({ "refusal": null, "wait": null })
    );
}
