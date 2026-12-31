//! The forms that write a **Comment** and a **Reply** (spec #480, "Writing" and "The API"; stories
//! 12 to 18; spec #516, "Where the browser lands"; story 16), through the router over a freshly
//! migrated Postgres per test: the page of the thread each answer leads to, the form it opens and the
//! code it carries.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use axum::http::{StatusCode, header};
use domain::problems::PostNumber;
use sqlx::PgPool;
use time::Duration;

use common::{
    LoggedIn, PROBLEM, SOLUTION, TestResponse, ana_and_two_posts, assert_sent_to, block,
    consent_to_the_older_notice, count, delete_problem_row, end_first_day_of,
    hide_comment_by_command, hide_problem, hide_solution, let_comments_age, logged_in_member,
    press, press_from_another_site, remove_comment_by_command, replies_uri, send_comment_as,
    send_reply_as, stored_comments, thread_uri, with_comment, with_comments_ago, with_reply,
};

/// The pages of [`PROBLEM`] and of [`SOLUTION`].
const PROBLEM_PAGE: &str = "/problemas/1-baches-en-la-avenida";
const SOLUTION_PAGE: &str = "/soluciones/1-mapita";

const POSTS: [(PostNumber, &str); 2] = [(PROBLEM, PROBLEM_PAGE), (SOLUTION, SOLUTION_PAGE)];

/// The field that names `post` in the form under a **Comment**.
fn post_field(post: PostNumber) -> String {
    format!("post={}-{}", post.kind.name(), post.number)
}

fn location(response: &TestResponse) -> &str {
    assert_eq!(response.status, StatusCode::SEE_OTHER, "{}", response.body);
    response.header(header::LOCATION)
}

/// 20 **Comments** by `poster` under `post`, which fill the first page of its thread.
async fn with_a_full_page(pool: &PgPool, poster: &LoggedIn, post: PostNumber) -> Vec<i64> {
    with_comments_ago(pool, poster, post, 20, Duration::hours(2)).await
}

// Written.

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn each_answer_leads_to_the_page_and_the_place_that_hold_what_was_written(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;

    for (post, page) in POSTS {
        let first = with_a_full_page(&pool, &ana, post).await[0];

        let comment = send_comment_as(&pool, &beto, post, "text=A+m%C3%AD+tambi%C3%A9n.").await;
        let written = stored_comments(&pool).await.pop().unwrap();
        assert_eq!(written.text.as_deref(), Some("A mí también."));
        assert_sent_to(
            &comment,
            &format!(
                "{page}?pagina=2&aviso=comentario-publicado#comentario-{}",
                written.number
            ),
        );

        let reply = send_reply_as(&pool, &beto, first, "text=Ya+no.").await;
        let first_reply = stored_comments(&pool).await.pop().unwrap();
        assert_eq!(first_reply.hangs_under, Some(first));
        assert_sent_to(
            &reply,
            &format!(
                "{page}?aviso=respuesta-publicada#comentario-{}",
                first_reply.number
            ),
        );
        let_comments_age(&pool, Duration::minutes(1)).await;

        let reply = send_reply_as(&pool, &beto, first_reply.number, "text=Gracias.").await;
        let second_reply = stored_comments(&pool).await.pop().unwrap();
        assert_eq!(second_reply.hangs_under, Some(first));
        assert_sent_to(
            &reply,
            &format!(
                "{page}?aviso=respuesta-publicada#comentario-{}",
                second_reply.number
            ),
        );
        let_comments_age(&pool, Duration::minutes(1)).await;
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_same_form_sent_twice_stores_one_and_both_answers_lead_to_it(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let answered = with_comment(&pool, &ana, PROBLEM, "¿Dónde?").await;
    let beto = logged_in_member(&pool, "Beto").await;

    let first = send_comment_as(&pool, &beto, PROBLEM, "text=Hola").await;
    let again = send_comment_as(&pool, &beto, PROBLEM, "text=Hola").await;
    let reply = send_reply_as(&pool, &beto, answered, "text=Hola").await;
    let reply_again = send_reply_as(&pool, &beto, answered, "text=Hola").await;

    assert_eq!(count(&pool, "comments").await, 3);
    assert!(location(&first).contains("aviso=comentario-publicado"));
    assert_eq!(location(&first), location(&again));
    assert!(location(&reply).contains("aviso=respuesta-publicada"));
    assert_eq!(location(&reply), location(&reply_again));
}

// Refused, in the order of the checks.

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_person_who_is_not_logged_in_is_led_to_log_in_and_back(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let mut hidden = 0;

    for (post, code) in [(PROBLEM, "problema-1"), (SOLUTION, "solucion-1")] {
        let answered = with_comment(&pool, &ana, post, "¿Dónde?").await;
        hidden = with_comment(&pool, &ana, post, "¿Cuándo?").await;

        let comment = press(&pool, &thread_uri(post), "text=Hola", None).await;
        let reply = press(&pool, &replies_uri(answered), "text=Hola", None).await;

        assert_sent_to(&comment, &format!("/entrar?destino={code}-comentar"));
        assert_sent_to(
            &reply,
            &format!("/entrar?destino={code}-comentario-{answered}"),
        );
    }
    // One nobody may see has nowhere to return to, as a number never given has not.
    hide_comment_by_command(&pool, hidden).await.unwrap();
    for number in [hidden, 99] {
        let reply = press(&pool, &replies_uri(number), "text=Hola", None).await;
        assert_sent_to(&reply, "/entrar");
    }
    assert_eq!(count(&pool, "comments").await, 4);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_member_on_an_older_consent_is_led_to_consent_again(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let answered = with_comment(&pool, &ana, PROBLEM, "¿Dónde?").await;
    let beto = logged_in_member(&pool, "Beto").await;
    // Judged before the block and the text.
    block(&pool, &beto, "spam").await;
    consent_to_the_older_notice(&pool, &beto).await;

    let comment = send_comment_as(&pool, &beto, SOLUTION, "text=").await;
    let reply = send_reply_as(&pool, &beto, answered, "text=").await;

    for response in [comment, reply] {
        assert_sent_to(&response, "/privacidad/aceptar");
    }
    assert_eq!(count(&pool, "comments").await, 1);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_blocked_member_is_refused_at_the_form_they_sent_with_its_text(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;
    block(&pool, &beto, "spam").await;

    for (post, page) in POSTS {
        let answered = with_comment(&pool, &ana, post, "¿Dónde?").await;

        let comment = send_comment_as(&pool, &beto, post, "text=").await;
        let reply = send_reply_as(&pool, &beto, answered, "text=Ya+no.").await;

        assert_sent_to(
            &comment,
            &format!("{page}?error=comentario-bloqueado#comentar"),
        );
        assert_sent_to(
            &reply,
            &format!(
                "{page}?error=comentario-bloqueado&responder={answered}&text=Ya%20no.\
                 #responder-{answered}"
            ),
        );
    }
    assert_eq!(count(&pool, "comments").await, 2);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_text_that_breaks_a_rule_comes_back_to_the_form_on_its_page(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;
    let on_the_first_page = with_a_full_page(&pool, &ana, PROBLEM).await[0];
    let comment = with_comment(&pool, &ana, PROBLEM, "¿Dónde?").await;
    let answered = with_reply(&pool, &ana, comment, "En la tercera.").await;
    let long = "a".repeat(2_001);

    let blank = send_comment_as(&pool, &beto, PROBLEM, "text=+&page=2").await;
    let too_long = send_comment_as(&pool, &beto, PROBLEM, &format!("text={long}&page=1")).await;
    // The form under a Reply is on the page that holds it, whatever the form says.
    let reply = send_reply_as(&pool, &beto, answered, "page=1").await;
    let on_the_first = send_reply_as(&pool, &beto, on_the_first_page, "page=2").await;

    assert_sent_to(
        &blank,
        &format!("{PROBLEM_PAGE}?pagina=2&error=comentario-vacio&text=%20#comentar"),
    );
    assert_sent_to(
        &too_long,
        &format!("{PROBLEM_PAGE}?error=comentario-largo&text={long}#comentar"),
    );
    assert_sent_to(
        &reply,
        &format!(
            "{PROBLEM_PAGE}?pagina=2&error=comentario-vacio&responder={answered}\
             #responder-{answered}"
        ),
    );
    assert_sent_to(
        &on_the_first,
        &format!(
            "{PROBLEM_PAGE}?error=comentario-vacio&responder={on_the_first_page}\
             #responder-{on_the_first_page}"
        ),
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_page_that_is_none_of_the_thread_leads_to_one_that_is(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;
    with_a_full_page(&pool, &ana, PROBLEM).await;
    with_comment(&pool, &ana, PROBLEM, "¿Dónde?").await;

    // The site sends a page past the last to the last one, without the query string.
    for (asked, page) in [
        ("3", "?pagina=2&"),
        ("99999999999999999999", "?"),
        ("0", "?"),
        ("-1", "?"),
        ("dos", "?"),
        ("", "?"),
    ] {
        let refused = send_comment_as(&pool, &beto, PROBLEM, &format!("text=&page={asked}")).await;

        assert_sent_to(
            &refused,
            &format!("{PROBLEM_PAGE}{page}error=comentario-vacio#comentar"),
        );
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_text_too_long_for_an_address_is_left_out_and_the_address_says_so(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let answered = with_comment(&pool, &ana, PROBLEM, "¿Dónde?").await;
    let text = format!("text={}", "a".repeat(30_000));

    let refused = send_reply_as(&pool, &ana, answered, &text).await;

    assert_sent_to(
        &refused,
        &format!(
            "{PROBLEM_PAGE}?error=comentario-largo&responder={answered}&incompleto=1\
             #responder-{answered}"
        ),
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_post_that_is_gone_or_hidden_is_the_404_page_and_its_poster_is_told(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;
    let mut answered = Vec::new();
    for (post, _) in POSTS {
        answered.push(with_comment(&pool, &ana, post, "¿Dónde?").await);
    }
    hide_problem(&pool, 1, "spam", None).await;
    hide_solution(&pool, 1, "spam", None).await;

    for (((post, page), number), bare) in POSTS
        .into_iter()
        .zip(answered)
        .zip(["/problemas/1", "/soluciones/1"])
    {
        let body = format!("text=Hola&{}", post_field(post));
        assert_sent_to(&send_comment_as(&pool, &beto, post, &body).await, bare);
        assert_sent_to(&send_reply_as(&pool, &beto, number, &body).await, bare);
        let code = "error=comentario-publicacion-oculta";
        assert_sent_to(
            &send_comment_as(&pool, &ana, post, &body).await,
            &format!("{page}?{code}&text=Hola#comentar"),
        );
        assert_sent_to(
            &send_reply_as(&pool, &ana, number, &body).await,
            &format!("{page}?{code}&responder={number}&text=Hola#responder-{number}"),
        );
    }
    let never_given = send_comment_as(&pool, &beto, PostNumber::problem(99), "text=Hola").await;
    assert_sent_to(&never_given, "/problemas/99");
    assert_eq!(count(&pool, "comments").await, 2);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_reply_to_a_comment_gone_or_hidden_leads_to_the_form_at_the_end(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;

    for (post, page) in POSTS {
        with_a_full_page(&pool, &ana, post).await;
        let removed = with_comment(&pool, &ana, post, "Uno").await;
        remove_comment_by_command(&pool, removed).await.unwrap();
        let placeholder = with_comment(&pool, &ana, post, "Dos").await;
        with_reply(&pool, &ana, placeholder, "Dos y medio").await;
        remove_comment_by_command(&pool, placeholder).await.unwrap();
        // Beto's own, which he still reads, and one in view under one that is not.
        let his_own = with_comment(&pool, &beto, post, "Tres").await;
        hide_comment_by_command(&pool, his_own).await.unwrap();
        let hidden = with_comment(&pool, &ana, post, "Cuatro").await;
        let under_it = with_reply(&pool, &ana, hidden, "Cuatro y medio").await;
        hide_comment_by_command(&pool, hidden).await.unwrap();
        let_comments_age(&pool, Duration::minutes(1)).await;
        let stored = count(&pool, "comments").await;
        let body = format!("text=Ya+no.&page=2&{}", post_field(post));

        // A number never given answers the same, so that the answer tells none apart.
        for answered in [removed, placeholder, his_own, hidden, under_it, 999] {
            let refused = send_reply_as(&pool, &beto, answered, &body).await;

            assert_sent_to(
                &refused,
                &format!("{page}?pagina=2&error=comentario-no-disponible&text=Ya%20no.#comentar"),
            );
        }
        // Nor has any of them a form of its own when the text, judged before them, is what is refused.
        for answered in [removed, placeholder, his_own, hidden, under_it, 999] {
            let blank = format!("text=&page=2&{}", post_field(post));
            let refused = send_reply_as(&pool, &beto, answered, &blank).await;

            assert_sent_to(
                &refused,
                &format!("{page}?pagina=2&error=comentario-vacio#comentar"),
            );
        }
        assert_eq!(count(&pool, "comments").await, stored);
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_reply_to_no_comment_from_a_form_that_names_no_post_is_the_404_page(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;

    for post in [
        "",
        "problem",
        "problem-0",
        "problema-1",
        "https://otro.example/",
    ] {
        let refused = send_reply_as(&pool, &ana, 99, &format!("text=Hola&post={post}")).await;
        assert_sent_to(&refused, "/comentarios/99");
    }
    // Nor does one whose Post is gone too lead anywhere else than its own 404 page.
    let answered = with_comment(&pool, &ana, PROBLEM, "¿Dónde?").await;
    delete_problem_row(&pool, 1).await;
    let refused = send_reply_as(&pool, &ana, answered, "text=Hola&post=problem-1").await;
    assert_sent_to(&refused, "/problemas/1");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_same_comment_after_ten_minutes_is_refused_and_names_the_first(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let answered = with_comment(&pool, &ana, SOLUTION, "¿Dónde?").await;
    let beto = logged_in_member(&pool, "Beto").await;
    let comment = with_comment(&pool, &beto, SOLUTION, "Hola").await;
    let reply = with_reply(&pool, &beto, answered, "Hola").await;
    let_comments_age(&pool, Duration::minutes(10)).await;

    let comment_again = send_comment_as(&pool, &beto, SOLUTION, "text=Hola").await;
    let reply_again = send_reply_as(&pool, &beto, answered, "text=Hola").await;

    assert_sent_to(
        &comment_again,
        &format!(
            "{SOLUTION_PAGE}?error=comentario-repetido&comentario={comment}&text=Hola#comentar"
        ),
    );
    assert_sent_to(
        &reply_again,
        &format!(
            "{SOLUTION_PAGE}?error=comentario-repetido&responder={answered}&comentario={reply}\
             &text=Hola#responder-{answered}"
        ),
    );
    assert_eq!(count(&pool, "comments").await, 3);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_reply_past_the_hundredth_is_refused_at_the_form_it_was_sent_from(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let comment = with_comment(&pool, &ana, PROBLEM, "¿Dónde?").await;
    let mut last = comment;
    for place in 1..=100 {
        last = with_reply(&pool, &ana, comment, &format!("Respuesta {place}")).await;
    }
    let beto = logged_in_member(&pool, "Beto").await;

    let refused = send_reply_as(&pool, &beto, last, "text=Una+m%C3%A1s").await;

    assert_sent_to(
        &refused,
        &format!(
            "{PROBLEM_PAGE}?error=respuestas-completas&responder={last}&text=Una%20m%C3%A1s\
             #responder-{last}"
        ),
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_cap_refuses_with_its_code_and_its_wait(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let answered = with_comment(&pool, &ana, PROBLEM, "¿Dónde?").await;
    let beto = logged_in_member(&pool, "Beto").await;
    let refused_with = |code: &str| format!("{PROBLEM_PAGE}?error={code}&text=Hola#comentar");

    with_comment(&pool, &beto, SOLUTION, "Uno").await;
    with_comment(&pool, &beto, SOLUTION, "Dos").await;
    let by_the_minute = send_comment_as(&pool, &beto, PROBLEM, "text=Hola").await;
    let reply = send_reply_as(&pool, &beto, answered, "text=Hola").await;
    let_comments_age(&pool, Duration::hours(1)).await;
    with_comments_ago(&pool, &beto, SOLUTION, 8, Duration::hours(1)).await;
    let on_the_first_day = send_comment_as(&pool, &beto, PROBLEM, "text=Hola").await;
    end_first_day_of(&pool, &beto).await;
    with_comments_ago(&pool, &beto, PROBLEM, 40, Duration::hours(1)).await;
    let by_the_day = send_comment_as(&pool, &beto, PROBLEM, "text=Hola").await;
    with_comments_ago(&pool, &ana, SOLUTION, 200, Duration::minutes(30)).await;
    let across_the_site = send_comment_as(&pool, &beto, PROBLEM, "text=Hola").await;

    assert_sent_to(
        &by_the_minute,
        &refused_with("limite-comentarios-minuto&minutos=1"),
    );
    assert_sent_to(
        &reply,
        &format!(
            "{PROBLEM_PAGE}?error=limite-comentarios-minuto&responder={answered}&minutos=1\
             &text=Hola#responder-{answered}"
        ),
    );
    assert_sent_to(
        &on_the_first_day,
        &refused_with("limite-comentarios-primer-dia&horas=23"),
    );
    assert_sent_to(
        &by_the_day,
        &refused_with("limite-comentarios-diario&horas=23"),
    );
    let across_the_site = location(&across_the_site);
    assert!(
        across_the_site.contains("?error=limite-comentarios-sitio&minutos="),
        "{across_the_site}"
    );
}

// In the order the thread was being read in.

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_new_comment_leads_to_the_last_page_by_votes_and_to_the_first_newest_first(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;

    for (post, page) in POSTS {
        with_a_full_page(&pool, &ana, post).await;

        // The second of each pair is the same form sent again, which leads to the first one.
        for (body, there) in [
            ("text=Uno&orden=votos", "?pagina=2&"),
            ("text=Uno&orden=votos", "?pagina=2&"),
            ("text=Dos&orden=recientes", "?orden=recientes&"),
            ("text=Dos&orden=recientes", "?orden=recientes&"),
        ] {
            let sent = send_comment_as(&pool, &beto, post, body).await;
            let written = stored_comments(&pool).await.pop().unwrap().number;
            assert_sent_to(
                &sent,
                &format!("{page}{there}aviso=comentario-publicado#comentario-{written}"),
            );
        }
        let_comments_age(&pool, Duration::minutes(1)).await;
    }
    assert_eq!(count(&pool, "comments").await, 44);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_repeat_leads_to_the_page_that_holds_the_first_one_in_the_order_sent(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;

    for (post, page) in POSTS {
        let first = with_comment(&pool, &beto, post, "Hola").await;
        with_comments_ago(&pool, &ana, post, 20, Duration::ZERO).await;

        let by_votes = send_comment_as(&pool, &beto, post, "text=Hola").await;
        let newest_first = send_comment_as(&pool, &beto, post, "text=Hola&orden=recientes").await;

        let at_it = format!("aviso=comentario-publicado#comentario-{first}");
        assert_sent_to(&by_votes, &format!("{page}?{at_it}"));
        assert_sent_to(
            &newest_first,
            &format!("{page}?orden=recientes&pagina=2&{at_it}"),
        );
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_reply_leads_to_the_page_of_the_comment_it_hangs_under_in_the_order_sent(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;

    for (post, page) in POSTS {
        let oldest = with_a_full_page(&pool, &ana, post).await[0];
        let newest = with_comment(&pool, &ana, post, "¿Dónde?").await;

        for (answered, order, there) in [
            (oldest, "votos", "?"),
            (newest, "votos", "?pagina=2&"),
            (oldest, "recientes", "?orden=recientes&pagina=2&"),
            (newest, "recientes", "?orden=recientes&"),
        ] {
            let body = format!("text=En+{order}&orden={order}");
            let sent = send_reply_as(&pool, &beto, answered, &body).await;
            let written = stored_comments(&pool).await.pop().unwrap();
            assert_eq!(written.hangs_under, Some(answered));
            let at_it = format!(
                "{page}{there}aviso=respuesta-publicada#comentario-{}",
                written.number
            );
            assert_sent_to(&sent, &at_it);
            let again = send_reply_as(&pool, &beto, answered, &body).await;
            assert_sent_to(&again, &at_it);
            let_comments_age(&pool, Duration::minutes(1)).await;
        }
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_refusal_leads_back_to_its_form_and_its_page_in_the_order_sent(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;
    block(&pool, &beto, "spam").await;

    for (post, page) in POSTS {
        let oldest = with_a_full_page(&pool, &ana, post).await[0];
        let newest = with_comment(&pool, &ana, post, "¿Dónde?").await;

        for (sent_from, there) in [("1", "&"), ("2", "&pagina=2&"), ("9", "&pagina=2&")] {
            let body = format!("text=Hola&page={sent_from}&orden=recientes");
            assert_sent_to(
                &send_comment_as(&pool, &beto, post, &body).await,
                &format!(
                    "{page}?orden=recientes{there}error=comentario-bloqueado&text=Hola#comentar"
                ),
            );
        }
        for (answered, there) in [(oldest, "&pagina=2&"), (newest, "&")] {
            let sent = send_reply_as(&pool, &beto, answered, "text=Hola&orden=recientes").await;
            assert_sent_to(
                &sent,
                &format!(
                    "{page}?orden=recientes{there}error=comentario-bloqueado&responder={answered}\
                     &text=Hola#responder-{answered}"
                ),
            );
        }
        // The Comment answered is gone, so it is the form at the end, on the page the form names.
        let body = format!("text=Hola&page=2&orden=recientes&{}", post_field(post));
        assert_sent_to(
            &send_reply_as(&pool, &ana, 999, &body).await,
            &format!(
                "{page}?orden=recientes&pagina=2&error=comentario-no-disponible&text=Hola#comentar"
            ),
        );
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn an_order_that_is_none_of_the_two_is_the_default_and_never_part_of_the_address(
    pool: PgPool,
) {
    let ana = ana_and_two_posts(&pool).await;
    let answered = with_a_full_page(&pool, &ana, PROBLEM).await[0];
    with_comment(&pool, &ana, PROBLEM, "¿Dónde?").await;

    for order in ["", "antiguos", "https%3A%2F%2Fotro.example%2F"] {
        let body = format!("text=&page=2&orden={order}");
        assert_sent_to(
            &send_comment_as(&pool, &ana, PROBLEM, &body).await,
            &format!("{PROBLEM_PAGE}?pagina=2&error=comentario-vacio#comentar"),
        );
        assert_sent_to(
            &send_reply_as(&pool, &ana, answered, &body).await,
            &format!(
                "{PROBLEM_PAGE}?error=comentario-vacio&responder={answered}#responder-{answered}"
            ),
        );
    }
}

// Malformed, and from another site.

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_number_that_is_none_answers_404_and_another_site_403(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let cookie = Some(ana.cookie.as_str());

    for uri in [
        "/api/v1/problems/01/comments",
        "/api/v1/solutions/uno/comments",
        "/api/v1/comments/0/replies",
    ] {
        let answered = press(&pool, uri, "text=Hola", cookie).await;
        assert_eq!(answered.status, StatusCode::NOT_FOUND, "{uri}");
    }
    for uri in [thread_uri(PROBLEM), thread_uri(SOLUTION), replies_uri(1)] {
        let refused = press_from_another_site(&pool, &uri, "text=Hola", cookie).await;
        assert_eq!(refused.status, StatusCode::FORBIDDEN, "{uri}");
    }
    assert_eq!(count(&pool, "comments").await, 0);
}
