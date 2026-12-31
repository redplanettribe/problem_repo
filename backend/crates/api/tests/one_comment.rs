//! Reading one **Comment** by its number (spec #480, "The redirecting address", and #516, "Where the
//! browser lands" and "Removing, hiding, leaving and blocking"; ADR 0029), through the router on a
//! freshly migrated Postgres per test.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use axum::http::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;
use time::Duration;

use common::{
    LoggedIn, PROBLEM, SOLUTION, ana_and_two_posts, hide_comment_by_command, hide_problem,
    hide_solution, logged_in_member, read_as, remove_comment_by_command, with_comment,
    with_comments_ago, with_reply, with_votes_on_comments,
};

/// What `reader` (nobody when `None`) reads of the **Comment** numbered `number`.
async fn comment_read_by(pool: &PgPool, number: i64, reader: Option<&LoggedIn>) -> Value {
    let response = read_as(pool, &format!("/api/v1/comments/{number}"), reader).await;
    assert_eq!(response.status, StatusCode::OK);
    response.body
}

/// The page of the thread that holds the **Comment** numbered `number`, for anyone.
async fn page_of(pool: &PgPool, number: i64) -> i64 {
    comment_read_by(pool, number, None).await["page"]
        .as_i64()
        .unwrap()
}

/// Asserts that `reader` is answered for `asked`, written as an address writes it, what a number
/// never given is.
async fn assert_no_comment(pool: &PgPool, asked: &str, reader: Option<&LoggedIn>) {
    let response = read_as(pool, &format!("/api/v1/comments/{asked}"), reader).await;
    assert_eq!(response.status, StatusCode::NOT_FOUND, "{asked}");
    assert_eq!(
        response.body,
        json!({
            "type": "about:blank",
            "title": "Not Found",
            "status": 404,
            "detail": "no Comment has this number",
        }),
        "{asked}"
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_comment_names_its_post_its_page_and_its_text_in_pieces(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let posts = [
        (
            PROBLEM,
            json!({ "kind": "problem", "number": 1, "slug": "baches-en-la-avenida" }),
        ),
        (
            SOLUTION,
            json!({ "kind": "solution", "number": 1, "slug": "mapita" }),
        ),
    ];
    for (post, named) in posts {
        let number = with_comment(&pool, &ana, post, "Mira https://a.org.").await;
        let mut expected = json!({
            "post": named,
            "page": 1,
            "storedVotes": null,
            "text": [
                { "kind": "plain", "text": "Mira " },
                { "kind": "link", "text": "https://a.org" },
                { "kind": "plain", "text": "." },
            ],
        });

        assert_eq!(comment_read_by(&pool, number, None).await, expected);
        expected["storedVotes"] = json!(0);
        assert_eq!(comment_read_by(&pool, number, Some(&ana)).await, expected);
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn only_its_own_member_is_told_the_votes_stored_on_a_comment_hidden_or_not(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;
    for post in [PROBLEM, SOLUTION] {
        let comment = with_comment(&pool, &beto, post, "Uno").await;
        let reply = with_reply(&pool, &beto, comment, "Dos").await;
        with_votes_on_comments(&pool, &[&ana, &beto], &[comment]).await;
        with_votes_on_comments(&pool, &[&ana], &[reply]).await;

        for (number, votes) in [(comment, 2), (reply, 1)] {
            for reader in [None, Some(&ana)] {
                let read = comment_read_by(&pool, number, reader).await;
                assert_eq!(read["storedVotes"], Value::Null);
            }
            let own = comment_read_by(&pool, number, Some(&beto)).await;
            assert_eq!(own["storedVotes"], votes);
        }

        hide_comment_by_command(&pool, comment).await.unwrap();
        let own = comment_read_by(&pool, comment, Some(&beto)).await;
        assert_eq!(own["storedVotes"], 2);
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn under_a_hidden_post_its_poster_is_told_the_votes_stored_on_their_own_comments_alone(
    pool: PgPool,
) {
    let ana = ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;
    let mut written = Vec::new();
    for post in [PROBLEM, SOLUTION] {
        let anas = with_comment(&pool, &ana, post, "Uno").await;
        let betos = with_comment(&pool, &beto, post, "Dos").await;
        with_votes_on_comments(&pool, &[&ana, &beto], &[anas, betos]).await;
        written.push((anas, betos));
    }
    hide_problem(&pool, PROBLEM.number, "spam", None).await;
    hide_solution(&pool, SOLUTION.number, "spam", None).await;

    for (anas, betos) in written {
        let own = comment_read_by(&pool, anas, Some(&ana)).await;
        assert_eq!(own["storedVotes"], 2);
        let another = comment_read_by(&pool, betos, Some(&ana)).await;
        assert_eq!(another["storedVotes"], Value::Null);
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_comment_answers_the_page_that_holds_it_and_a_reply_that_of_its_comment(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    for post in [PROBLEM, SOLUTION] {
        let comments = with_comments_ago(&pool, &ana, post, 21, Duration::ZERO).await;
        // Written after every Comment, and none takes a place of the 20.
        let to_the_first = with_reply(&pool, &ana, comments[0], "A la primera.").await;
        let to_the_last = with_reply(&pool, &ana, comments[20], "A la última.").await;

        assert_eq!(page_of(&pool, comments[0]).await, 1);
        assert_eq!(page_of(&pool, comments[19]).await, 1);
        assert_eq!(page_of(&pool, comments[20]).await, 2);
        assert_eq!(page_of(&pool, to_the_first).await, 1);
        assert_eq!(page_of(&pool, to_the_last).await, 2);
        let reply = comment_read_by(&pool, to_the_last, None).await;
        assert_eq!(reply["text"][0]["text"], "A la última.");
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn votes_that_move_a_comment_to_another_page_move_the_page_answered(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    for post in [PROBLEM, SOLUTION] {
        let comments = with_comments_ago(&pool, &ana, post, 21, Duration::ZERO).await;
        let to_the_last = with_reply(&pool, &ana, comments[20], "A la última.").await;

        // A Reply's move nothing.
        with_votes_on_comments(&pool, &[&ana], &[to_the_last]).await;
        assert_eq!(page_of(&pool, comments[20]).await, 2);

        with_votes_on_comments(&pool, &[&ana], &comments[20..]).await;
        for number in [comments[20], to_the_last, comments[0], comments[18]] {
            assert_eq!(page_of(&pool, number).await, 1);
        }
        assert_eq!(page_of(&pool, comments[19]).await, 2);
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_hidden_comment_answers_its_own_member_the_page_of_one_with_no_votes(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;
    with_comments_ago(&pool, &ana, PROBLEM, 20, Duration::ZERO).await;
    let hidden = with_comment(&pool, &beto, PROBLEM, "Oculto.").await;
    let in_view = with_reply(&pool, &ana, hidden, "Bajo el oculto.").await;
    with_votes_on_comments(&pool, &[&ana], &[hidden]).await;
    assert_eq!(page_of(&pool, in_view).await, 1);

    hide_comment_by_command(&pool, hidden).await.unwrap();

    let own = comment_read_by(&pool, hidden, Some(&beto)).await;
    assert_eq!(own["page"], 2);
    assert_eq!(page_of(&pool, in_view).await, 2);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_hidden_comment_with_no_reply_takes_no_place_before_a_comment(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let comments = with_comments_ago(&pool, &ana, PROBLEM, 21, Duration::ZERO).await;

    hide_comment_by_command(&pool, comments[0]).await.unwrap();

    assert_eq!(page_of(&pool, comments[20]).await, 1);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_number_never_given_answers_404_and_so_does_what_is_no_number(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let number = with_comment(&pool, &ana, PROBLEM, "Sigue igual.").await;

    let next = (number + 1).to_string();
    let with_a_zero = format!("0{number}");
    for asked in [
        &next,
        "0",
        "-1",
        &with_a_zero,
        "uno",
        "%FF",
        "9223372036854775808",
    ] {
        assert_no_comment(&pool, asked, None).await;
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_comment_under_a_hidden_post_is_read_only_by_whoever_posted_the_post(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;
    let mut comments = Vec::new();
    for post in [PROBLEM, SOLUTION] {
        let comment = with_comment(&pool, &beto, post, "A mí también.").await;
        comments.push(comment);
        comments.push(with_reply(&pool, &beto, comment, "Y a mi vecino.").await);
    }
    hide_problem(&pool, PROBLEM.number, "spam", None).await;
    hide_solution(&pool, SOLUTION.number, "spam", None).await;

    for number in comments {
        assert_eq!(comment_read_by(&pool, number, Some(&ana)).await["page"], 1);
        // Beto too, who wrote the Comment there.
        for reader in [None, Some(&beto)] {
            assert_no_comment(&pool, &number.to_string(), reader).await;
        }
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_hidden_comment_answers_404_to_anyone_but_its_own_member(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;
    for post in [PROBLEM, SOLUTION] {
        let hidden = with_comment(&pool, &beto, post, "Oculto.").await;
        let in_view = with_reply(&pool, &ana, hidden, "Bajo el oculto.").await;
        let hidden_reply = with_reply(&pool, &beto, hidden, "Oculta también.").await;
        for number in [hidden, hidden_reply] {
            hide_comment_by_command(&pool, number).await.unwrap();

            for reader in [None, Some(&ana)] {
                assert_no_comment(&pool, &number.to_string(), reader).await;
            }
            let own = comment_read_by(&pool, number, Some(&beto)).await;
            assert_eq!(own["page"], 1);
        }

        // The Reply in view under it keeps its own address.
        assert_eq!(page_of(&pool, in_view).await, 1);
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn each_reader_is_answered_the_page_that_holds_the_comment_for_them(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;
    for post in [PROBLEM, SOLUTION] {
        let hidden = with_comment(&pool, &beto, post, "Uno").await;
        let others = with_comments_ago(&pool, &ana, post, 20, Duration::ZERO).await;
        let reply = with_reply(&pool, &ana, others[19], "Respuesta").await;
        hide_comment_by_command(&pool, hidden).await.unwrap();

        // The Hidden one takes a place before them for Beto alone.
        for number in [others[19], reply] {
            for (reader, page) in [(None, 1), (Some(&ana), 1), (Some(&beto), 2)] {
                let comment = comment_read_by(&pool, number, reader).await;
                assert_eq!(comment["page"], page);
            }
        }
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_removed_comment_answers_404_whether_or_not_it_left_a_placeholder(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    for post in [PROBLEM, SOLUTION] {
        let with_none = with_comment(&pool, &ana, post, "Uno").await;
        let with_a_reply = with_comment(&pool, &ana, post, "Dos").await;
        let reply = with_reply(&pool, &ana, with_a_reply, "Tres").await;
        for number in [with_none, with_a_reply] {
            remove_comment_by_command(&pool, number).await.unwrap();

            for reader in [None, Some(&ana)] {
                assert_no_comment(&pool, &number.to_string(), reader).await;
            }
        }

        // The Reply that stays keeps its own address.
        assert_eq!(page_of(&pool, reply).await, 1);
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_placeholder_takes_a_place_before_a_comment_only_while_a_reply_is_in_view(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let comments = with_comments_ago(&pool, &ana, PROBLEM, 21, Duration::ZERO).await;
    let reply = with_reply(&pool, &ana, comments[0], "Respuesta").await;

    remove_comment_by_command(&pool, comments[0]).await.unwrap();
    assert_eq!(page_of(&pool, comments[20]).await, 2);

    hide_comment_by_command(&pool, reply).await.unwrap();
    assert_eq!(page_of(&pool, comments[20]).await, 1);
}
