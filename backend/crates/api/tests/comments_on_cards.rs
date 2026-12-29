//! What the card of a **Post** of either kind says of its **Comments** (spec #480, "The lists";
//! story 11): how many everyone sees, in every read that lists it, as the count of its thread and
//! what the thread shows somebody not logged in, on a freshly migrated Postgres per test.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use axum::http::StatusCode;
use domain::problems::{PostKind, PostNumber};
use serde_json::Value;
use sqlx::PgPool;

use common::{
    LoggedIn, NewProblem, NewSolution, PROBLEM, SOLUTION, ana_and_two_posts,
    hide_comment_by_command, hide_comment_with_replies_by_command, hide_problem, hide_solution,
    logged_in_member, read_as, remove_comment_by_command, thread_uri, unhide_comment_by_command,
    with_comment, with_problem, with_reply, with_solution,
};

/// Every read whose items are cards of the kind of `post`, which is one of [`ana_and_two_posts`],
/// and the field the page hangs from when the answer is more than the page: the list in either
/// order, a search that matches the Post, one that finds it similar and Ana's **Public page**.
const fn lists_of(kind: PostKind) -> [(&'static str, Option<&'static str>); 5] {
    match kind {
        PostKind::Problem => [
            ("/api/v1/problems", None),
            ("/api/v1/problems?order=votes", None),
            ("/api/v1/problems/search?q=avenida", None),
            ("/api/v1/problems/search?q=avenidda", None),
            ("/api/v1/members/ana/problems", Some("problems")),
        ],
        PostKind::Solution => [
            ("/api/v1/solutions", None),
            ("/api/v1/solutions?order=votes", None),
            ("/api/v1/solutions/search?q=mapita", None),
            ("/api/v1/solutions/search?q=mapitta", None),
            ("/api/v1/members/ana/solutions", Some("solutions")),
        ],
    }
}

async fn answered(pool: &PgPool, uri: &str, reader: Option<&LoggedIn>) -> Value {
    let answer = read_as(pool, uri, reader).await;
    assert_eq!(answer.status, StatusCode::OK, "{uri}: {}", answer.body);
    answer.body
}

/// How many **Comments** the thread of `post` shows somebody not logged in, each counted where it
/// stands: neither a line in the place of one.
async fn shown_in_the_thread(pool: &PgPool, post: PostNumber) -> usize {
    let thread = answered(pool, &thread_uri(post), None).await;
    assert_eq!(thread["totalPages"], 1);
    let places = thread["comments"].as_array().unwrap();
    places
        .iter()
        .map(|place| {
            let replies = place["replies"].as_array().unwrap().len();
            replies + usize::from(place["kind"] == "comment")
        })
        .sum()
}

/// Asserts that every card of `post` says `count`, as `reader` is answered, and that its thread
/// counts and shows as many.
async fn assert_counted(pool: &PgPool, post: PostNumber, reader: Option<&LoggedIn>, count: usize) {
    for (uri, field) in lists_of(post.kind) {
        let answer = answered(pool, uri, reader).await;
        let cards = &field.map_or(&answer, |field| &answer[field])["items"];
        assert_eq!(cards.as_array().unwrap().len(), 1, "{uri}: {cards}");
        assert_eq!(cards[0]["commentCount"], count, "{uri}");
    }
    let thread = answered(pool, &thread_uri(post), reader).await;
    assert_eq!(thread["commentCount"], count);
    assert_eq!(shown_in_the_thread(pool, post).await, count);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_card_counts_the_comments_and_replies_everyone_sees_as_its_thread_does(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;
    for post in [PROBLEM, SOLUTION] {
        assert_counted(&pool, post, None, 0).await;

        let hidden = with_comment(&pool, &beto, post, "Vendo celulares.").await;
        with_reply(&pool, &ana, hidden, "Esto no va aquí.").await;
        let removed = with_comment(&pool, &beto, post, "Me equivoqué.").await;
        let under_the_removed = with_reply(&pool, &ana, removed, "No importa.").await;
        let alone = with_comment(&pool, &beto, post, "Compren aquí.").await;
        let with_a_hidden_reply = with_comment(&pool, &ana, post, "Sigue igual.").await;
        let hidden_reply = with_reply(&pool, &beto, with_a_hidden_reply, "Vendo motos.").await;
        assert_counted(&pool, post, None, 7).await;

        for number in [hidden, alone, hidden_reply] {
            hide_comment_by_command(&pool, number).await.unwrap();
        }
        remove_comment_by_command(&pool, removed).await.unwrap();
        // Beto still reads his Hidden ones in the thread, and in no count.
        for reader in [None, Some(&ana), Some(&beto)] {
            assert_counted(&pool, post, reader, 3).await;
        }

        // The last Reply under the placeholder: both go from the thread.
        hide_comment_by_command(&pool, under_the_removed)
            .await
            .unwrap();
        assert_counted(&pool, post, None, 2).await;

        unhide_comment_by_command(&pool, hidden).await.unwrap();
        assert_counted(&pool, post, None, 3).await;
        hide_comment_with_replies_by_command(&pool, hidden)
            .await
            .unwrap();
        assert_counted(&pool, post, None, 1).await;
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn each_card_of_a_page_counts_its_own_comments_whatever_the_other_kind_has(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let second = with_problem(&pool, &ana, NewProblem::titled("Veredas rotas")).await;
    with_solution(&pool, &ana, NewSolution::named("Veredas"), second).await;
    let second = PostNumber::problem(second);
    for text in ["Uno.", "Dos."] {
        with_comment(&pool, &ana, second, text).await;
    }
    with_comment(&pool, &ana, SOLUTION, "Tres.").await;

    for (uri, counted) in [
        ("/api/v1/problems", [(2, 2), (1, 0)]),
        ("/api/v1/solutions", [(2, 0), (1, 1)]),
    ] {
        let list = answered(&pool, uri, None).await;
        let cards = list["items"].as_array().unwrap().iter();
        let cards: Vec<_> = cards
            .map(|card| {
                let field = |name: &str| card[name].as_i64().unwrap();
                (field("number"), field("commentCount"))
            })
            .collect();
        assert_eq!(cards, counted, "{uri}");
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_card_of_a_hidden_post_still_counts_its_comments_to_whoever_posted_it(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    for post in [PROBLEM, SOLUTION] {
        with_comment(&pool, &ana, post, "Sigue igual.").await;
    }
    hide_problem(&pool, PROBLEM.number, "spam", None).await;
    hide_solution(&pool, SOLUTION.number, "spam", None).await;

    for kind in [PostKind::Problem, PostKind::Solution] {
        let [.., (uri, field)] = lists_of(kind);
        let page = answered(&pool, uri, Some(&ana)).await;
        let card = &page[field.unwrap()]["items"][0];
        assert_eq!(card["hidden"], true, "{uri}");
        assert_eq!(card["commentCount"], 1, "{uri}");
    }
}
