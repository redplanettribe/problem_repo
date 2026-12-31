//! The private list of a **Member's** own **Comments** (spec #480, "The private list,
//! /perfil/comentarios"; stories 26, 27 and 28), through the router over a freshly migrated Postgres
//! per test: what it holds, its pages, the count beside it, the read of one, with the **Votes** that go
//! with it (spec #516, "Removing, hiding, leaving and blocking"), and where a removal pressed from it
//! leads.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use axum::http::StatusCode;
use domain::problems::PostNumber;
use serde_json::{Value, json};
use sqlx::PgPool;
use time::Duration;

use common::{
    LoggedIn, PROBLEM, SOLUTION, ana_and_two_posts, assert_sent_to, block, comment_removal_uri,
    consent_to_the_older_notice, hide_comment_by_command, hide_problem, hide_solution,
    logged_in_member, press, press_remove_comment_as, read_as, remove_comment_as, stored_comments,
    with_comment, with_comments_ago, with_reply, with_votes_on_comments,
};

const LIST: &str = "/api/v1/me/comments";

fn one(number: i64) -> String {
    format!("{LIST}/{number}")
}

async fn answered(pool: &PgPool, uri: &str, reader: &LoggedIn) -> Value {
    let answer = read_as(pool, uri, Some(reader)).await;
    assert_eq!(answer.status, StatusCode::OK, "{uri}: {}", answer.body);
    answer.body
}

/// The numbers of the **Comments** on the page at `uri`, in its order.
async fn numbers_on(pool: &PgPool, uri: &str, reader: &LoggedIn) -> Vec<i64> {
    let page = answered(pool, uri, reader).await;
    let items = page["items"].as_array().unwrap().iter();
    items.map(|item| item["number"].as_i64().unwrap()).collect()
}

/// What `reader` is told of the **Comment** numbered `number`, on their list and in the read of it
/// alone, which agree but for the **Votes** stored on it, which only the second tells.
async fn told_of(pool: &PgPool, reader: &LoggedIn, number: i64) -> Value {
    let list = answered(pool, LIST, reader).await;
    let items = list["items"].as_array().unwrap();
    let listed = items.iter().find(|item| item["number"] == number).unwrap();
    let mut alone = answered(pool, &one(number), reader).await;
    let stored_votes = alone.as_object_mut().unwrap().remove("storedVotes");
    assert!(stored_votes.is_some_and(|votes| votes.is_i64()));
    assert_eq!(alone, *listed);
    listed.clone()
}

/// How many **Votes** the read of the **Comment** numbered `number` alone says are stored on it.
async fn stored_votes(pool: &PgPool, reader: &LoggedIn, number: i64) -> Value {
    answered(pool, &one(number), reader).await["storedVotes"].take()
}

/// `member` presses "Sí, eliminar" on the **Comment** numbered `number`, on the confirmation page
/// reached from page `page` of their list.
async fn press_remove_from_the_list(
    pool: &PgPool,
    member: &LoggedIn,
    number: i64,
    page: i64,
) -> common::TestResponse {
    let uri = comment_removal_uri(number);
    press(pool, &uri, &format!("page={page}"), Some(&member.cookie)).await
}

/// The first page of the list, which says that a **Comment** was removed.
const REMOVED_FROM_THE_LIST: &str = "/perfil/comentarios?aviso=comentario-eliminado";

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn it_holds_a_members_comments_and_replies_under_both_kinds_newest_first_and_nobody_elses(
    pool: PgPool,
) {
    let ana = ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;
    let first = with_comment(&pool, &beto, PROBLEM, "Mira https://mapa.example/ ya").await;
    let anas = with_comment(&pool, &ana, SOLUTION, "Gracias.").await;
    let second = with_reply(&pool, &beto, anas, "De nada.").await;
    let third = with_comment(&pool, &beto, SOLUTION, "Funciona.").await;

    assert_eq!(numbers_on(&pool, LIST, &beto).await, [third, second, first]);
    assert_eq!(numbers_on(&pool, LIST, &ana).await, [anas]);

    let mut told = told_of(&pool, &beto, first).await;
    assert!(told["writtenAt"].take().is_string());
    assert_eq!(
        told,
        json!({
            "number": first,
            "post": {
                "kind": "problem",
                "number": 1,
                "slug": "baches-en-la-avenida",
                "title": "Baches en la avenida",
                "hidden": false,
            },
            "writtenAt": null,
            "hidden": false,
            "replyCount": 0,
            "text": [
                { "kind": "plain", "text": "Mira " },
                { "kind": "link", "text": "https://mapa.example/" },
                { "kind": "plain", "text": " ya" },
            ],
        })
    );
    let under_the_solution = &told_of(&pool, &beto, second).await["post"];
    assert_eq!(under_the_solution["kind"], "solution");
    assert_eq!(under_the_solution["title"], "Mapita");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn it_has_20_to_a_page_and_the_count_of_the_member_is_all_of_them(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let mut numbers = with_comments_ago(&pool, &ana, PROBLEM, 21, Duration::minutes(5)).await;
    numbers.reverse();
    hide_comment_by_command(&pool, numbers[3]).await.unwrap();

    let first = answered(&pool, LIST, &ana).await;
    assert_eq!(numbers_on(&pool, LIST, &ana).await, numbers[..20]);
    let second = format!("{LIST}?page=2");
    assert_eq!(numbers_on(&pool, &second, &ana).await, numbers[20..]);
    let past = format!("{LIST}?page=3");
    assert_eq!(numbers_on(&pool, &past, &ana).await, [0; 0]);

    assert_eq!(first["page"], 1);
    assert_eq!(first["perPage"], 20);
    assert_eq!(first["total"], 21);
    let me = answered(&pool, "/api/v1/me", &ana).await;
    assert_eq!(me["commentCount"], 21);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn under_a_hidden_post_nothing_is_told_of_the_post_but_to_whoever_posted_it(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;
    let mut written = Vec::new();
    for (post, title) in [(PROBLEM, "Baches en la avenida"), (SOLUTION, "Mapita")] {
        let anas = with_comment(&pool, &ana, post, "Uno").await;
        let betos = with_comment(&pool, &beto, post, "Dos").await;
        written.push((anas, betos, title));
    }
    hide_problem(&pool, 1, "spam", None).await;
    hide_solution(&pool, 1, "spam", None).await;

    for (anas, betos, title) in written {
        let to_the_poster = told_of(&pool, &ana, anas).await;
        assert_eq!(to_the_poster["post"]["title"], title);
        assert_eq!(to_the_poster["post"]["hidden"], true);

        let to_another = told_of(&pool, &beto, betos).await;
        assert_eq!(to_another["post"], Value::Null);
        assert_eq!(to_another["text"][0]["text"], "Dos");
    }
    let me = answered(&pool, "/api/v1/me", &beto).await;
    assert_eq!(me["commentCount"], 2);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_hidden_comment_is_marked_and_a_removed_one_is_gone_from_the_list_and_the_count(
    pool: PgPool,
) {
    let ana = ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;
    let hidden = with_comment(&pool, &beto, PROBLEM, "Uno").await;
    let removed = with_comment(&pool, &beto, PROBLEM, "Dos").await;
    with_reply(&pool, &ana, removed, "Queda.").await;
    hide_comment_by_command(&pool, hidden).await.unwrap();
    remove_comment_as(&pool, &beto, removed).await.unwrap();

    assert_eq!(numbers_on(&pool, LIST, &beto).await, [hidden]);
    assert_eq!(told_of(&pool, &beto, hidden).await["hidden"], true);
    let me = answered(&pool, "/api/v1/me", &beto).await;
    assert_eq!(me["commentCount"], 1);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn it_counts_the_replies_that_would_stay_without_somebody_elses_hidden_ones(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;
    let comment = with_comment(&pool, &beto, PROBLEM, "Uno").await;
    let betos = with_reply(&pool, &beto, comment, "Dos").await;
    with_reply(&pool, &ana, comment, "Tres").await;
    let anas_hidden = with_reply(&pool, &ana, comment, "Cuatro").await;
    for hidden in [betos, anas_hidden] {
        hide_comment_by_command(&pool, hidden).await.unwrap();
    }

    assert_eq!(told_of(&pool, &beto, comment).await["replyCount"], 2);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_read_of_one_counts_the_votes_stored_on_it_hidden_or_under_a_hidden_post_too(
    pool: PgPool,
) {
    let ana = ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;
    let mut written = Vec::new();
    for post in [PROBLEM, SOLUTION] {
        let comment = with_comment(&pool, &beto, post, "Uno").await;
        let reply = with_reply(&pool, &beto, comment, "Dos").await;
        let with_none = with_comment(&pool, &beto, post, "Tres").await;
        with_votes_on_comments(&pool, &[&ana, &beto], &[comment]).await;
        with_votes_on_comments(&pool, &[&ana], &[reply]).await;
        written.extend([(comment, 2), (reply, 1), (with_none, 0)]);
    }

    for (number, votes) in &written {
        assert_eq!(stored_votes(&pool, &beto, *number).await, *votes);
    }
    hide_comment_by_command(&pool, written[0].0).await.unwrap();
    hide_problem(&pool, 1, "spam", None).await;
    hide_solution(&pool, 1, "spam", None).await;
    for (number, votes) in &written {
        assert_eq!(stored_votes(&pool, &beto, *number).await, *votes);
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_member_on_an_older_consent_and_a_blocked_one_read_it(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let number = with_comment(&pool, &ana, PROBLEM, "Uno").await;
    consent_to_the_older_notice(&pool, &ana).await;
    block(&pool, &ana, "spam").await;

    assert_eq!(told_of(&pool, &ana, number).await["number"], number);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_comment_that_is_not_theirs_is_no_comment_and_nobody_logged_in_reads_none(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;
    let betos = with_comment(&pool, &beto, PROBLEM, "Uno").await;

    for uri in [one(betos), one(999), format!("{LIST}/01")] {
        let answer = read_as(&pool, &uri, Some(&ana)).await;
        assert_eq!(answer.status, StatusCode::NOT_FOUND, "{uri}");
    }
    for uri in [LIST.to_owned(), one(betos)] {
        let answer = read_as(&pool, &uri, None).await;
        assert_eq!(answer.status, StatusCode::UNAUTHORIZED, "{uri}");
    }
    let no_page = read_as(&pool, &format!("{LIST}?page=0"), Some(&ana)).await;
    assert_eq!(no_page.status, StatusCode::BAD_REQUEST);
}

// Removed from the list.

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_removal_pressed_from_the_list_returns_to_its_page_or_to_the_last_when_that_one_went(
    pool: PgPool,
) {
    let ana = ana_and_two_posts(&pool).await;
    let numbers = with_comments_ago(&pool, &ana, PROBLEM, 22, Duration::minutes(5)).await;

    let second = press_remove_from_the_list(&pool, &ana, numbers[1], 2).await;
    let emptied = press_remove_from_the_list(&pool, &ana, numbers[0], 2).await;
    let again = press_remove_from_the_list(&pool, &ana, numbers[0], 1).await;

    assert_sent_to(
        &second,
        "/perfil/comentarios?pagina=2&aviso=comentario-eliminado",
    );
    assert_sent_to(&emptied, REMOVED_FROM_THE_LIST);
    assert_sent_to(&again, REMOVED_FROM_THE_LIST);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_comment_under_somebody_elses_hidden_post_is_removed_from_the_list(pool: PgPool) {
    ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;
    let number = with_comment(&pool, &beto, PROBLEM, "Uno").await;
    hide_problem(&pool, 1, "spam", None).await;

    let removed = press_remove_from_the_list(&pool, &beto, number, 1).await;

    assert_sent_to(&removed, REMOVED_FROM_THE_LIST);
    assert_eq!(stored_comments(&pool).await, []);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_member_on_an_older_consent_returns_to_the_list_wherever_they_pressed_it(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;
    let mut written = Vec::new();
    for member in [&ana, &beto] {
        for post in [PROBLEM, SOLUTION] {
            let number = with_comment(&pool, member, post, "Uno").await;
            written.push((member, number, post));
        }
        consent_to_the_older_notice(&pool, member).await;
    }

    for (member, number, post) in written {
        // The page is one of the thread, and says nothing of the list's.
        let removed = press_remove_comment_as(&pool, member, number, post, 2).await;
        assert_sent_to(&removed, REMOVED_FROM_THE_LIST);
    }
    assert_eq!(stored_comments(&pool).await, []);
}

/// A **Post** nobody posted, for a form that names a thread its **Member** does not see.
const NO_POST: PostNumber = PostNumber::problem(999);

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_removal_whose_thread_is_gone_returns_to_the_list(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let number = with_comment(&pool, &ana, PROBLEM, "Uno").await;

    let removed = press_remove_comment_as(&pool, &ana, number, NO_POST, 1).await;

    assert_sent_to(&removed, REMOVED_FROM_THE_LIST);
}
