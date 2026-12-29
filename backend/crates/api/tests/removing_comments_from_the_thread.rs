//! The route a **Member** removes their **Comment** by (spec #480, "Removing"; stories 24, 25 and 29),
//! through the router over a freshly migrated Postgres per test: who may, the page each answer leads to
//! with the code it carries, and what the thread then shows. The rows a removal leaves are in
//! `removing_comments.rs`.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use axum::http::StatusCode;
use domain::problems::PostNumber;
use sqlx::PgPool;
use time::Duration;

use common::{
    PROBLEM, SOLUTION, ana_and_two_posts, assert_sent_to, block, comment_removal_uri,
    consent_to_the_older_notice, hide_comment_by_command, hide_problem, hide_solution,
    let_comments_age, logged_in_member, press, press_from_another_site, press_remove_comment_as,
    read_as, stored_comments, thread_uri, with_comment, with_comments_ago, with_reply,
};

/// The pages of [`PROBLEM`] and of [`SOLUTION`].
const PROBLEM_PAGE: &str = "/problemas/1-baches-en-la-avenida";
const SOLUTION_PAGE: &str = "/soluciones/1-mapita";

const POSTS: [(PostNumber, &str); 2] = [(PROBLEM, PROBLEM_PAGE), (SOLUTION, SOLUTION_PAGE)];

/// The first page of the thread on `page`, which says that a **Comment** was removed.
fn removed_from(page: &str) -> String {
    format!("{page}?aviso=comentario-eliminado#comentarios")
}

/// The first page of the **Member's** own list, which says the same: where they go with no thread to go
/// back to.
const THE_LIST: &str = "/perfil/comentarios?aviso=comentario-eliminado";

/// The numbers of the **Comments** that hold a text.
async fn standing(pool: &PgPool) -> Vec<i64> {
    let rows = stored_comments(pool).await.into_iter();
    rows.filter(|row| row.text.is_some())
        .map(|row| row.number)
        .collect()
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_member_removes_their_comment_and_their_reply_and_nothing_of_theirs_is_left(
    pool: PgPool,
) {
    let ana = ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;
    for (post, page) in POSTS {
        let comment = with_comment(&pool, &beto, post, "Sigue igual.").await;
        let betos = with_reply(&pool, &beto, comment, "Desde marzo.").await;
        let anas = with_reply(&pool, &ana, comment, "Gracias.").await;

        for number in [betos, comment] {
            let removed = press_remove_comment_as(&pool, &beto, number, post, 1).await;
            assert_sent_to(&removed, &removed_from(page));
        }

        let thread = read_as(&pool, &thread_uri(post), Some(&beto)).await.body;
        let place = &thread["comments"][0];
        let mut fields: Vec<_> = place.as_object().unwrap().keys().collect();
        fields.sort();
        assert_eq!(fields, ["kind", "number", "replies", "takesReplies"]);
        assert_eq!(place["kind"], "removed");
        assert_eq!(place["replies"].as_array().unwrap().len(), 1);
        assert_eq!(place["replies"][0]["number"], anas);
        assert_eq!(thread["commentCount"], 1);
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn it_returns_to_the_page_it_was_pressed_on_or_to_the_last_when_that_one_went(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let numbers = with_comments_ago(&pool, &ana, PROBLEM, 22, Duration::minutes(5)).await;

    let last_two = &numbers[20..];
    let second = press_remove_comment_as(&pool, &ana, last_two[0], PROBLEM, 2).await;
    let emptied = press_remove_comment_as(&pool, &ana, last_two[1], PROBLEM, 2).await;

    assert_sent_to(
        &second,
        &format!("{PROBLEM_PAGE}?pagina=2&aviso=comentario-eliminado#comentarios"),
    );
    assert_sent_to(&emptied, &removed_from(PROBLEM_PAGE));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_second_press_says_the_same(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let number = with_comment(&pool, &ana, SOLUTION, "Uno").await;

    for _ in 0..2 {
        let removed = press_remove_comment_as(&pool, &ana, number, SOLUTION, 1).await;
        assert_sent_to(&removed, &removed_from(SOLUTION_PAGE));
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_blocked_member_and_one_on_an_older_consent_who_returns_to_their_list_remove_a_hidden_one_too(
    pool: PgPool,
) {
    ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;
    let carla = logged_in_member(&pool, "Carla").await;
    let mut written = Vec::new();
    // The page of somebody else's Post would send Carla on to accept the notice in force.
    for (member, to_the_list) in [(&beto, false), (&carla, true)] {
        for (post, page) in POSTS {
            let returned_to = if to_the_list {
                THE_LIST.to_owned()
            } else {
                removed_from(page)
            };
            let shown = with_comment(&pool, member, post, "Uno").await;
            let hidden = with_comment(&pool, member, post, "Dos").await;
            hide_comment_by_command(&pool, hidden).await.unwrap();
            written
                .extend([shown, hidden].map(|number| (member, number, post, returned_to.clone())));
        }
    }
    block(&pool, &beto, "spam").await;
    consent_to_the_older_notice(&pool, &carla).await;

    for (member, number, post, returned_to) in written {
        let removed = press_remove_comment_as(&pool, member, number, post, 1).await;
        assert_sent_to(&removed, &returned_to);
    }

    assert_eq!(stored_comments(&pool).await, []);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn under_a_hidden_post_it_returns_its_poster_to_the_thread_and_anyone_else_to_their_list(
    pool: PgPool,
) {
    let ana = ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;
    let mut written = Vec::new();
    for (post, page) in POSTS {
        let anas = with_comment(&pool, &ana, post, "Uno").await;
        let betos = with_comment(&pool, &beto, post, "Dos").await;
        written.push((anas, betos, post, page));
    }
    hide_problem(&pool, 1, "spam", None).await;
    hide_solution(&pool, 1, "spam", None).await;

    for (anas, betos, post, page) in written {
        let by_the_poster = press_remove_comment_as(&pool, &ana, anas, post, 1).await;
        let by_another = press_remove_comment_as(&pool, &beto, betos, post, 1).await;

        assert_sent_to(&by_the_poster, &removed_from(page));
        assert_sent_to(&by_another, THE_LIST);
    }
    assert_eq!(stored_comments(&pool).await, []);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_form_that_names_no_thread_removes_all_the_same_and_returns_to_the_list(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;

    for body in ["", "post=nada-1&page=1", "post=problem-999", "post=problem"] {
        let number = with_comment(&pool, &ana, PROBLEM, "Uno").await;
        let cookie = Some(ana.cookie.as_str());

        let removed = press(&pool, &comment_removal_uri(number), body, cookie).await;

        assert_sent_to(&removed, THE_LIST);
        assert_eq!(standing(&pool).await, [0; 0], "{body}");
    }
}

// Refused.

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_comment_that_is_not_theirs_to_remove_is_the_404_page_to_who_posted_the_post_too(
    pool: PgPool,
) {
    let ana = ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;
    let betos = with_comment(&pool, &beto, PROBLEM, "Uno").await;
    let hidden = with_comment(&pool, &beto, PROBLEM, "Dos").await;
    hide_comment_by_command(&pool, hidden).await.unwrap();
    // The place of one of Ana's own, removed too long ago for its record to name her.
    let placeholder = with_comment(&pool, &ana, PROBLEM, "Tres").await;
    with_reply(&pool, &beto, placeholder, "Cuatro").await;
    let_comments_age(&pool, Duration::hours(25)).await;
    press_remove_comment_as(&pool, &ana, placeholder, PROBLEM, 1).await;
    let before = stored_comments(&pool).await;

    for number in [betos, hidden, placeholder, 999] {
        let refused = press_remove_comment_as(&pool, &ana, number, PROBLEM, 1).await;
        assert_sent_to(&refused, &format!("/comentarios/{number}"));
    }

    assert_eq!(stored_comments(&pool).await, before);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_person_who_is_not_logged_in_is_led_to_log_in_and_back_to_the_comment(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;

    for (post, code) in [(PROBLEM, "problema-1"), (SOLUTION, "solucion-1")] {
        let number = with_comment(&pool, &ana, post, "Uno").await;

        let refused = press(&pool, &comment_removal_uri(number), "", None).await;

        assert_sent_to(
            &refused,
            &format!("/entrar?destino={code}-comentario-{number}"),
        );
        assert!(standing(&pool).await.contains(&number));
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_number_that_is_none_answers_404_and_another_site_403(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let number = with_comment(&pool, &ana, PROBLEM, "Uno").await;
    let cookie = Some(ana.cookie.as_str());

    let no_number = press(&pool, "/api/v1/comments/01/remove", "", cookie).await;
    let uri = comment_removal_uri(number);
    let from_elsewhere = press_from_another_site(&pool, &uri, "", cookie).await;

    assert_eq!(no_number.status, StatusCode::NOT_FOUND);
    assert_eq!(from_elsewhere.status, StatusCode::FORBIDDEN);
    assert_eq!(standing(&pool).await, [number]);
}
