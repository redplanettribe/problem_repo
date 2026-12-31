//! The two forms of the pill of a **Comment**, which cast and withdraw a **Vote** (spec #516, "After
//! pressing the pill" and "The API"; stories 1 to 3, 6 to 9 and 21), through the router over a freshly
//! migrated Postgres per test: the page of the site each answer leads to, and the **Votes** left.
//!
//! What the use cases refuse, each on its own, is in `comment_votes.rs`, and what the routes leave in
//! the logs in `comment_vote_form_logging.rs`.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use axum::body::Body;
use axum::http::{Method, StatusCode, header};
use domain::comments::application::{CommentingState, SentTo};
use domain::problems::{CapReached, PostNumber};
use sqlx::PgPool;
use time::Duration;

use common::{
    LoggedIn, NODE_PEER, PROBLEM, SOLUTION, Site, ana_and_two_posts, assert_sent_to, block,
    comment_vote_uri, comment_vote_withdrawal_uri, commenting_state_of,
    consent_to_the_older_notice, count, from_the_site, hide_comment_by_command, hide_problem,
    hide_solution, leave_by_command, lock_comment, logged_in_member, press,
    press_from_another_site, press_vote_on_comment_as, press_withdraw_vote_on_comment_as,
    remove_comment_as, remove_comment_by_command, until_a_statement_waits, until_statements_wait,
    votes_on_comments, with_comment, with_comments_ago, with_reply, with_votes_on_comments,
    write_comment_as,
};

/// Each **Post**, the page of it, and how a login destination and a bare address name it.
const POSTS: [(PostNumber, &str, &str); 2] = [
    (PROBLEM, "/problemas/1-baches-en-la-avenida", "problema-1"),
    (SOLUTION, "/soluciones/1-mapita", "solucion-1"),
];

/// The code a **Blocked** **Member** is told.
const BLOCKED: &str = "error=voto-comentario-bloqueado";

/// Both forms of the pill of the **Comment** numbered `number`.
fn both_forms(number: i64) -> [String; 2] {
    [
        comment_vote_uri(number),
        comment_vote_withdrawal_uri(number),
    ]
}

/// Asserts that `member`, or nobody, who presses either form of the pill of `number` is sent to
/// `location`.
async fn assert_both_lead_to(
    pool: &PgPool,
    member: Option<&LoggedIn>,
    number: i64,
    location: &str,
) {
    for uri in both_forms(number) {
        let cookie = member.map(|member| member.cookie.as_str());
        let response = press(pool, &uri, "orden=votos", cookie).await;
        assert_sent_to(&response, location);
    }
}

/// 21 **Comments** under `post`, one more than a page holds.
async fn a_page_and_one(pool: &PgPool, poster: &LoggedIn, post: PostNumber) -> Vec<i64> {
    with_comments_ago(pool, poster, post, 21, Duration::hours(2)).await
}

// Cast and withdrawn.

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_vote_cast_or_withdrawn_or_already_so_leads_back_to_the_comment_or_the_reply(
    pool: PgPool,
) {
    let ana = ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;
    for (post, page, _) in POSTS {
        let comment = with_comment(&pool, &ana, post, "Uno").await;
        let reply = with_reply(&pool, &ana, comment, "Dos").await;
        for number in [comment, reply] {
            let back = format!("{page}#comentario-{number}");
            for _ in 0..2 {
                let cast = press_vote_on_comment_as(&pool, &beto, number, "").await;
                assert_sent_to(&cast, &back);
                assert_eq!(
                    votes_on_comments(&pool).await,
                    [(number, "Beto".to_owned())]
                );
            }
            for _ in 0..2 {
                let withdrawn = press_withdraw_vote_on_comment_as(&pool, &beto, number, "").await;
                assert_sent_to(&withdrawn, &back);
                assert_eq!(count(&pool, "comment_votes").await, 0);
            }
        }
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_vote_that_moves_a_comment_to_another_page_leads_to_the_new_one(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    for (post, page, _) in POSTS {
        let last = a_page_and_one(&pool, &ana, post).await[20];

        let cast = press_vote_on_comment_as(&pool, &ana, last, "orden=votos").await;
        let withdrawn = press_withdraw_vote_on_comment_as(&pool, &ana, last, "orden=votos").await;

        assert_sent_to(&cast, &format!("{page}#comentario-{last}"));
        assert_sent_to(&withdrawn, &format!("{page}?pagina=2#comentario-{last}"));
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_vote_on_a_reply_leads_to_the_page_of_the_comment_it_hangs_under(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    for (post, page, _) in POSTS {
        let comments = a_page_and_one(&pool, &ana, post).await;
        let of_the_first = with_reply(&pool, &ana, comments[0], "A la primera").await;
        let of_the_last = with_reply(&pool, &ana, comments[20], "A la última").await;

        let first = press_vote_on_comment_as(&pool, &ana, of_the_first, "").await;
        let last = press_vote_on_comment_as(&pool, &ana, of_the_last, "").await;
        let newest_first =
            press_vote_on_comment_as(&pool, &ana, of_the_first, "orden=recientes").await;

        assert_sent_to(&first, &format!("{page}#comentario-{of_the_first}"));
        assert_sent_to(&last, &format!("{page}?pagina=2#comentario-{of_the_last}"));
        assert_sent_to(
            &newest_first,
            &format!("{page}?orden=recientes&pagina=2#comentario-{of_the_first}"),
        );
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn pressed_in_newest_first_it_leads_back_in_that_order_and_any_other_is_the_default(
    pool: PgPool,
) {
    let ana = ana_and_two_posts(&pool).await;
    for (post, page, _) in POSTS {
        let comments = a_page_and_one(&pool, &ana, post).await;
        let (first, last) = (comments[0], comments[20]);

        // The Vote puts the oldest first among the most voted, and moves nothing here.
        let oldest = press_vote_on_comment_as(&pool, &ana, first, "orden=recientes").await;
        let newest = press_withdraw_vote_on_comment_as(&pool, &ana, last, "orden=recientes").await;

        assert_sent_to(
            &oldest,
            &format!("{page}?orden=recientes&pagina=2#comentario-{first}"),
        );
        assert_sent_to(
            &newest,
            &format!("{page}?orden=recientes#comentario-{last}"),
        );
        for body in [
            "",
            "orden=",
            "orden=antiguos",
            "orden=https%3A%2F%2Fotro.example%2F",
            "pagina=2",
        ] {
            let response = press_vote_on_comment_as(&pool, &ana, first, body).await;
            assert_sent_to(&response, &format!("{page}#comentario-{first}"));
        }
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn it_leads_to_the_page_that_holds_the_comment_for_who_voted(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;
    // Its line takes a place for its own Member alone, and pushes the last one to their second page.
    let betos = with_comment(&pool, &beto, PROBLEM, "De Beto").await;
    let last = with_comments_ago(&pool, &ana, PROBLEM, 20, Duration::hours(2)).await[19];
    hide_comment_by_command(&pool, betos).await.unwrap();
    let (_, page, _) = POSTS[0];

    let by_ana = press_withdraw_vote_on_comment_as(&pool, &ana, last, "").await;
    let by_beto = press_withdraw_vote_on_comment_as(&pool, &beto, last, "").await;

    assert_sent_to(&by_ana, &format!("{page}#comentario-{last}"));
    assert_sent_to(&by_beto, &format!("{page}?pagina=2#comentario-{last}"));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_reply_in_view_under_a_hidden_comment_or_a_placeholder_leads_back_to_itself(
    pool: PgPool,
) {
    let ana = ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;
    let mut in_view = Vec::new();
    for (post, page, _) in POSTS {
        let hidden = with_comment(&pool, &ana, post, "Oculto").await;
        let removed = with_comment(&pool, &ana, post, "Eliminado").await;
        for above in [hidden, removed] {
            in_view.push((page, with_reply(&pool, &ana, above, "Queda").await));
        }
        hide_comment_by_command(&pool, hidden).await.unwrap();
        remove_comment_by_command(&pool, removed).await.unwrap();
    }

    for (page, reply) in &in_view {
        for member in [&ana, &beto] {
            let cast = press_vote_on_comment_as(&pool, member, *reply, "").await;
            assert_sent_to(&cast, &format!("{page}#comentario-{reply}"));
        }
    }
    assert_eq!(count(&pool, "comment_votes").await, 8);
    block(&pool, &beto, "spam").await;
    for (page, reply) in in_view {
        let told = format!("{page}?{BLOCKED}#comentarios");
        assert_both_lead_to(&pool, Some(&beto), reply, &told).await;
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_member_votes_while_the_site_wide_cap_on_commenting_is_full(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;
    let first = with_comments_ago(&pool, &ana, PROBLEM, 200, Duration::minutes(30)).await[0];
    let closed = commenting_state_of(&pool, &beto).await;
    assert!(
        matches!(closed, CommentingState::CapReached(CapReached::SiteWide(_))),
        "{closed:?}"
    );
    assert!(
        write_comment_as(&pool, &beto, SentTo::Post(PROBLEM), "Uno más")
            .await
            .is_err()
    );

    let cast = press_vote_on_comment_as(&pool, &beto, first, "").await;

    let (_, page, _) = POSTS[0];
    assert_sent_to(&cast, &format!("{page}#comentario-{first}"));
    assert_eq!(votes_on_comments(&pool).await, [(first, "Beto".to_owned())]);
}

// Refusals.

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn nobody_logged_in_is_led_to_log_in_and_back_to_the_comment_and_stores_nothing(
    pool: PgPool,
) {
    let ana = ana_and_two_posts(&pool).await;
    for (post, _, name) in POSTS {
        let comment = with_comment(&pool, &ana, post, "Uno").await;
        let reply = with_reply(&pool, &ana, comment, "Dos").await;
        for number in [comment, reply] {
            let login = format!("/entrar?destino={name}-comentario-{number}");
            assert_both_lead_to(&pool, None, number, &login).await;
        }
    }
    assert_eq!(count(&pool, "comment_votes").await, 0);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_member_who_left_the_site_is_led_to_log_in(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;
    let mut written = Vec::new();
    for (post, _, name) in POSTS {
        let comment = with_comment(&pool, &ana, post, "Uno").await;
        let reply = with_reply(&pool, &ana, comment, "Dos").await;
        written.extend([(comment, name), (reply, name)]);
    }
    leave_by_command(&pool, &beto).await;

    for (number, name) in written {
        let login = format!("/entrar?destino={name}-comentario-{number}");
        assert_both_lead_to(&pool, Some(&beto), number, &login).await;
    }
    assert_eq!(count(&pool, "comment_votes").await, 0);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_member_who_leaves_while_voting_is_led_to_log_in(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;
    let comment = with_comment(&pool, &ana, PROBLEM, "Uno").await;
    // Holds Beto's row, which the leave waits for first and then the Vote, sent while he was still a
    // Member.
    let mut held = pool.begin().await.unwrap();
    sqlx::query("SELECT FROM members WHERE id = $1 FOR UPDATE")
        .bind(beto.member.id().as_uuid())
        .execute(&mut *held)
        .await
        .unwrap();

    let ((), cast, ()) = tokio::join!(
        leave_by_command(&pool, &beto),
        async {
            until_a_statement_waits(&pool).await;
            press_vote_on_comment_as(&pool, &beto, comment, "").await
        },
        async {
            until_statements_wait(&pool, 2).await;
            held.commit().await.unwrap();
        },
    );

    let login = format!("/entrar?destino=problema-1-comentario-{comment}");
    assert_sent_to(&cast, &login);
    assert_eq!(count(&pool, "comment_votes").await, 0);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_member_on_an_older_consent_is_led_to_consent_again(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;
    consent_to_the_older_notice(&pool, &beto).await;
    for (post, ..) in POSTS {
        let comment = with_comment(&pool, &ana, post, "Uno").await;
        let reply = with_reply(&pool, &ana, comment, "Dos").await;
        for number in [comment, reply] {
            assert_both_lead_to(&pool, Some(&beto), number, "/privacidad/aceptar").await;
        }
    }
    assert_eq!(count(&pool, "comment_votes").await, 0);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_blocked_member_is_told_at_the_head_of_the_thread_and_their_votes_stay(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;
    let mut written = Vec::new();
    for (post, page, _) in POSTS {
        let last = a_page_and_one(&pool, &ana, post).await[20];
        let reply = with_reply(&pool, &ana, last, "Dos").await;
        with_votes_on_comments(&pool, &[&beto], &[reply]).await;
        written.push((page, last, reply));
    }
    block(&pool, &beto, "spam").await;
    let before = votes_on_comments(&pool).await;

    for (page, last, reply) in written {
        for number in [last, reply] {
            let told = format!("{page}?pagina=2&{BLOCKED}#comentarios");
            assert_both_lead_to(&pool, Some(&beto), number, &told).await;
            let newest_first =
                press_vote_on_comment_as(&pool, &beto, number, "orden=recientes").await;
            assert_sent_to(
                &newest_first,
                &format!("{page}?orden=recientes&{BLOCKED}#comentarios"),
            );
        }
    }
    assert_eq!(votes_on_comments(&pool).await, before);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn what_is_no_comment_anyone_can_read_is_the_404_page_to_its_member_and_a_blocked_one_too(
    pool: PgPool,
) {
    let ana = ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;
    let mut none = vec![999];
    for (post, ..) in POSTS {
        // Its own Member still reads each Hidden one.
        let hidden = with_comment(&pool, &ana, post, "Oculto").await;
        let above = with_comment(&pool, &ana, post, "Uno").await;
        let hidden_reply = with_reply(&pool, &ana, above, "Oculta").await;
        let removed = with_comment(&pool, &ana, post, "Eliminado").await;
        let removed_reply = with_reply(&pool, &ana, above, "Eliminada").await;
        let placeholder = with_comment(&pool, &ana, post, "Con respuesta").await;
        with_reply(&pool, &ana, placeholder, "Queda").await;
        for number in [hidden, hidden_reply] {
            hide_comment_by_command(&pool, number).await.unwrap();
        }
        for number in [removed, removed_reply, placeholder] {
            remove_comment_by_command(&pool, number).await.unwrap();
        }
        none.extend([hidden, hidden_reply, removed, removed_reply, placeholder]);
    }
    block(&pool, &beto, "spam").await;

    for number in none {
        let not_found = format!("/comentarios/{number}");
        for member in [&ana, &beto] {
            assert_both_lead_to(&pool, Some(member), number, &not_found).await;
        }
        // The login page alone, which says nothing of which it is.
        assert_both_lead_to(&pool, None, number, "/entrar").await;
    }
    assert_eq!(count(&pool, "comment_votes").await, 0);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn under_a_hidden_post_it_is_the_404_page_to_its_poster_too_and_the_votes_stay(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;
    let mut under = Vec::new();
    for (post, ..) in POSTS {
        let comment = with_comment(&pool, &ana, post, "Uno").await;
        let reply = with_reply(&pool, &ana, comment, "Dos").await;
        under.extend([comment, reply]);
    }
    with_votes_on_comments(&pool, &[&ana], &under).await;
    let before = votes_on_comments(&pool).await;
    hide_problem(&pool, PROBLEM.number, "spam", None).await;
    hide_solution(&pool, SOLUTION.number, "spam", None).await;

    for blocked in [false, true] {
        if blocked {
            block(&pool, &ana, "spam").await;
        }
        for number in &under {
            for member in [&ana, &beto] {
                let not_found = format!("/comentarios/{number}");
                assert_both_lead_to(&pool, Some(member), *number, &not_found).await;
            }
        }
    }
    assert_eq!(votes_on_comments(&pool).await, before);
}

// At the same moment as another write.

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn two_casts_at_once_store_one_vote_and_both_lead_to_the_comment(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let comment = with_comment(&pool, &ana, PROBLEM, "Uno").await;
    let mut held = pool.begin().await.unwrap();
    lock_comment(&mut held, comment).await;

    let (first, second, ()) = tokio::join!(
        press_vote_on_comment_as(&pool, &ana, comment, ""),
        press_vote_on_comment_as(&pool, &ana, comment, ""),
        async {
            until_statements_wait(&pool, 2).await;
            held.commit().await.unwrap();
        },
    );

    let (_, page, _) = POSTS[0];
    for cast in [first, second] {
        assert_sent_to(&cast, &format!("{page}#comentario-{comment}"));
    }
    assert_eq!(
        votes_on_comments(&pool).await,
        [(comment, "Ana".to_owned())]
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_vote_cast_while_the_comment_is_removed_leaves_none_and_is_the_404_page(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;
    let comment = with_comment(&pool, &ana, PROBLEM, "Uno").await;
    with_reply(&pool, &ana, comment, "Dos").await;
    // Holds the Comment until the removal and then the cast wait for it, in that order.
    let mut held = pool.begin().await.unwrap();
    lock_comment(&mut held, comment).await;

    let (removal, cast, ()) = tokio::join!(
        remove_comment_as(&pool, &ana, comment),
        async {
            until_a_statement_waits(&pool).await;
            press_vote_on_comment_as(&pool, &beto, comment, "").await
        },
        async {
            until_statements_wait(&pool, 2).await;
            held.commit().await.unwrap();
        },
    );

    removal.unwrap();
    assert_sent_to(&cast, &format!("/comentarios/{comment}"));
    assert_eq!(count(&pool, "comment_votes").await, 0);
}

// What is no press of the pill.

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_number_that_is_none_answers_404_another_site_403_and_no_form_400(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let comment = with_comment(&pool, &ana, PROBLEM, "Uno").await;
    let cookie = Some(ana.cookie.as_str());

    for number in ["uno", "0", "01", "-1"] {
        for action in ["vote", "vote/withdraw"] {
            let uri = format!("/api/v1/comments/{number}/{action}");
            let response = press(&pool, &uri, "", cookie).await;
            assert_eq!(response.status, StatusCode::NOT_FOUND, "{uri}");
        }
    }
    for uri in both_forms(comment) {
        let elsewhere = press_from_another_site(&pool, &uri, "", cookie).await;
        assert_eq!(elsewhere.status, StatusCode::FORBIDDEN);
        let no_form = from_the_site(Method::POST, &uri)
            .header(header::CONTENT_TYPE, "application/json")
            .header(header::COOKIE, &ana.cookie)
            .body(Body::from("{}"))
            .unwrap();
        let no_form = Site::new(&pool).send_from(NODE_PEER, no_form).await;
        assert_eq!(no_form.status, StatusCode::BAD_REQUEST);
    }
    assert_eq!(count(&pool, "comment_votes").await, 0);
}
