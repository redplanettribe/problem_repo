//! Editing a **Comment** (spec #480, "Editing"; stories 8 and 23), through the router over a freshly
//! migrated Postgres per test: what is stored, what the thread then shows, and the page each answer
//! leads to with the code it carries.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use axum::http::{StatusCode, header};
use domain::problems::PostNumber;
use serde_json::Value;
use sqlx::PgPool;
use time::{Duration, OffsetDateTime};

use common::{
    LoggedIn, PROBLEM, SOLUTION, ana_and_two_posts, assert_sent_to, block, comment_edit_uri,
    consent_to_the_older_notice, hide_comment_by_command, hide_problem, hide_solution,
    leave_by_command, let_comments_age, lock_comment, logged_in_member, press,
    press_from_another_site, read_as, remove_comment_by_command, send_comment_as,
    send_comment_edit_as, stored_comments, thread_uri, until_a_statement_waits, with_comment,
    with_comments_ago, with_reply, write_comment_hide,
};

/// The pages of [`PROBLEM`] and of [`SOLUTION`].
const PROBLEM_PAGE: &str = "/problemas/1-baches-en-la-avenida";
const SOLUTION_PAGE: &str = "/soluciones/1-mapita";

const POSTS: [(PostNumber, &str); 2] = [(PROBLEM, PROBLEM_PAGE), (SOLUTION, SOLUTION_PAGE)];

/// The text and the date of the last edit of the **Comment** numbered `number`, as stored.
async fn stored(pool: &PgPool, number: i64) -> (Option<String>, Option<OffsetDateTime>) {
    sqlx::query_as("SELECT text, edited_at FROM comments WHERE number = $1")
        .bind(number)
        .fetch_one(pool)
        .await
        .unwrap()
}

/// Asserts that the **Comment** numbered `number` still reads `text` and was never edited.
async fn assert_untouched(pool: &PgPool, number: i64, text: &str) {
    assert_eq!(stored(pool, number).await, (Some(text.to_owned()), None));
}

/// How many tables hold `text` anywhere in a row.
async fn tables_holding(pool: &PgPool, text: &str) -> i64 {
    sqlx::query_scalar(
        "SELECT count(*) FROM information_schema.tables
         WHERE table_schema = 'public' AND table_type = 'BASE TABLE'
           AND query_to_xml(format('SELECT * FROM %I', table_name), true, false, '')::text
               LIKE '%' || $1 || '%'",
    )
    .bind(text)
    .fetch_one(pool)
    .await
    .unwrap()
}

/// The first place of the thread of `post`, as `reader` reads it.
async fn first_place(pool: &PgPool, reader: &LoggedIn, post: PostNumber) -> Value {
    read_as(pool, &thread_uri(post), Some(reader)).await.body["comments"][0].clone()
}

// Saved.

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_member_edits_their_comment_and_their_reply_and_each_shows_the_date(pool: PgPool) {
    ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;

    for (post, page) in POSTS {
        let comment = with_comment(&pool, &beto, post, "Sigue igual.").await;
        let reply = with_reply(&pool, &beto, comment, "Desde marzo.").await;
        let_comments_age(&pool, Duration::days(90)).await;

        for number in [comment, reply] {
            let saved =
                send_comment_edit_as(&pool, &beto, number, "text=+Ya+no.%0D%0AGracias.+").await;

            assert_sent_to(
                &saved,
                &format!("{page}?aviso=comentario-editado#comentario-{number}"),
            );
        }
        let place = first_place(&pool, &beto, post).await;
        for shown in [&place, &place["replies"][0]] {
            assert_eq!(shown["text"][0]["text"], "Ya no.\nGracias.");
            assert!(shown["editedAt"].is_string(), "{shown}");
            assert_ne!(shown["editedAt"], shown["writtenAt"]);
        }
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_saved_edit_leads_to_the_page_of_the_thread_that_holds_the_comment(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    with_comments_ago(&pool, &ana, PROBLEM, 20, Duration::hours(2)).await;
    let number = with_comment(&pool, &ana, PROBLEM, "Sigue igual.").await;

    let saved = send_comment_edit_as(&pool, &ana, number, "text=Ya+no.").await;

    assert_sent_to(
        &saved,
        &format!("{PROBLEM_PAGE}?pagina=2&aviso=comentario-editado#comentario-{number}"),
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_same_text_saved_again_is_answered_as_saved_and_marks_nothing(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let number = with_comment(&pool, &ana, PROBLEM, "Sigue\n\nigual.").await;

    // As a browser sends the text as stored: its line breaks are CRLF.
    let body = "text=Sigue%0D%0A%0D%0Aigual.+";
    let saved = send_comment_edit_as(&pool, &ana, number, body).await;

    assert_sent_to(
        &saved,
        &format!("{PROBLEM_PAGE}?aviso=comentario-editado#comentario-{number}"),
    );
    assert_untouched(&pool, number, "Sigue\n\nigual.").await;
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn no_earlier_version_is_kept_in_any_table(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let number = with_comment(&pool, &ana, PROBLEM, "Llamen al 0991234567").await;
    assert_eq!(tables_holding(&pool, "0991234567").await, 1);

    send_comment_edit_as(&pool, &ana, number, "text=Llamen+al+municipio").await;

    assert_eq!(tables_holding(&pool, "0991234567").await, 0);
    assert_eq!(tables_holding(&pool, "Llamen al municipio").await, 1);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn an_edit_at_a_cap_is_saved_and_counts_toward_none(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    // The 10 of a first day, the last 2 of them within the minute.
    with_comments_ago(&pool, &ana, PROBLEM, 8, Duration::hours(2)).await;
    with_comment(&pool, &ana, PROBLEM, "Uno").await;
    let number = with_comment(&pool, &ana, PROBLEM, "Dos").await;
    let refused = send_comment_as(&pool, &ana, PROBLEM, "text=Tres").await;
    assert!(
        refused
            .header(header::LOCATION)
            .contains("error=limite-comentarios")
    );

    for text in ["Tres", "Cuatro", "Cinco"] {
        let saved = send_comment_edit_as(&pool, &ana, number, &format!("text={text}")).await;

        assert_sent_to(
            &saved,
            &format!("{PROBLEM_PAGE}?aviso=comentario-editado#comentario-{number}"),
        );
    }
    assert_eq!(stored(&pool, number).await.0.as_deref(), Some("Cinco"));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn an_edit_equal_to_another_comment_in_the_same_place_is_saved(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    with_comment(&pool, &ana, PROBLEM, "Sigue igual.").await;
    let number = with_comment(&pool, &ana, PROBLEM, "Ya no.").await;

    let saved = send_comment_edit_as(&pool, &ana, number, "text=Sigue+igual.").await;

    assert_sent_to(
        &saved,
        &format!("{PROBLEM_PAGE}?aviso=comentario-editado#comentario-{number}"),
    );
    assert_eq!(
        stored(&pool, number).await.0.as_deref(),
        Some("Sigue igual.")
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_reply_in_view_under_a_hidden_comment_is_edited(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;
    let hidden = with_comment(&pool, &ana, PROBLEM, "¿Dónde?").await;
    let reply = with_reply(&pool, &beto, hidden, "En la tercera.").await;
    hide_comment_by_command(&pool, hidden).await.unwrap();

    let saved = send_comment_edit_as(&pool, &beto, reply, "text=En+la+cuarta.").await;

    assert_sent_to(
        &saved,
        &format!("{PROBLEM_PAGE}?aviso=comentario-editado#comentario-{reply}"),
    );
}

// Refused, in the order of the checks.

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_person_who_is_not_logged_in_is_led_to_log_in_and_back_to_the_comment(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;

    for (post, code) in [(PROBLEM, "problema-1"), (SOLUTION, "solucion-1")] {
        let number = with_comment(&pool, &ana, post, "¿Dónde?").await;

        let refused = press(&pool, &comment_edit_uri(number), "text=Hola", None).await;

        assert_sent_to(
            &refused,
            &format!("/entrar?destino={code}-comentario-{number}"),
        );
        assert_untouched(&pool, number, "¿Dónde?").await;
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_member_on_an_older_consent_is_led_to_consent_again(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let number = with_comment(&pool, &ana, PROBLEM, "¿Dónde?").await;
    // Judged before the block and the text.
    block(&pool, &ana, "spam").await;
    consent_to_the_older_notice(&pool, &ana).await;

    let refused = send_comment_edit_as(&pool, &ana, number, "text=").await;

    assert_sent_to(&refused, "/privacidad/aceptar");
    assert_untouched(&pool, number, "¿Dónde?").await;
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_blocked_member_is_refused_on_the_edit_page_with_the_text(pool: PgPool) {
    ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;
    let mut written = Vec::new();
    for (post, page) in POSTS {
        written.push((with_comment(&pool, &beto, post, "¿Dónde?").await, page));
    }
    block(&pool, &beto, "spam").await;

    for (number, page) in written {
        let refused = send_comment_edit_as(&pool, &beto, number, "text=Ya+no.").await;

        assert_sent_to(
            &refused,
            &format!("{page}/comentarios/{number}/editar?error=comentario-bloqueado&text=Ya%20no."),
        );
        assert_untouched(&pool, number, "¿Dónde?").await;
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_comment_that_is_not_theirs_to_edit_is_the_404_page(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;
    let carla = logged_in_member(&pool, "Carla").await;
    let anas = with_comment(&pool, &ana, PROBLEM, "¿Dónde?").await;
    let anas_hidden = with_comment(&pool, &ana, PROBLEM, "¿Cuándo?").await;
    hide_comment_by_command(&pool, anas_hidden).await.unwrap();
    let placeholder = with_comment(&pool, &beto, PROBLEM, "Uno").await;
    with_reply(&pool, &ana, placeholder, "Dos").await;
    remove_comment_by_command(&pool, placeholder).await.unwrap();
    let removed = with_comment(&pool, &beto, PROBLEM, "Tres").await;
    remove_comment_by_command(&pool, removed).await.unwrap();
    let by_nobody = with_comment(&pool, &carla, PROBLEM, "Cuatro").await;
    leave_by_command(&pool, &carla).await;
    let before = stored_comments(&pool).await;

    for number in [anas, anas_hidden, placeholder, removed, by_nobody, 999] {
        // Whatever the text is: whose it is comes first.
        for body in ["text=Hola", "text="] {
            let refused = send_comment_edit_as(&pool, &beto, number, body).await;

            assert_sent_to(&refused, &format!("/comentarios/{number}"));
        }
    }
    assert_eq!(stored_comments(&pool).await, before);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_hidden_comment_is_refused_on_the_edit_page_with_the_text(pool: PgPool) {
    ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;

    for (post, page) in POSTS {
        let number = with_comment(&pool, &beto, post, "¿Dónde?").await;
        hide_comment_by_command(&pool, number).await.unwrap();

        let refused = send_comment_edit_as(&pool, &beto, number, "text=Ya+no.").await;

        assert_sent_to(
            &refused,
            &format!("{page}/comentarios/{number}/editar?error=comentario-oculto&text=Ya%20no."),
        );
        assert_untouched(&pool, number, "¿Dónde?").await;
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn under_a_hidden_post_only_its_poster_is_told_and_anyone_else_is_led_to_the_404_page(
    pool: PgPool,
) {
    let ana = ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;
    let mut written = Vec::new();
    for (post, page) in POSTS {
        let anas = with_comment(&pool, &ana, post, "¿Dónde?").await;
        let betos = with_comment(&pool, &beto, post, "¿Cuándo?").await;
        written.push((anas, betos, page));
    }
    hide_problem(&pool, 1, "spam", None).await;
    hide_solution(&pool, 1, "spam", None).await;

    for (anas, betos, page) in written {
        let told = send_comment_edit_as(&pool, &ana, anas, "text=Ya+no.").await;
        let led_away = send_comment_edit_as(&pool, &beto, betos, "text=Ya+no.").await;

        assert_sent_to(
            &told,
            &format!(
                "{page}/comentarios/{anas}/editar?error=comentario-publicacion-oculta&text=Ya%20no."
            ),
        );
        assert_sent_to(&led_away, &format!("/comentarios/{betos}"));
        assert_untouched(&pool, anas, "¿Dónde?").await;
        assert_untouched(&pool, betos, "¿Cuándo?").await;
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_text_that_breaks_a_rule_is_refused_on_the_edit_page_with_the_text(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let comment = with_comment(&pool, &ana, PROBLEM, "¿Dónde?").await;
    let number = with_reply(&pool, &ana, comment, "En la tercera.").await;
    let edit_page = format!("{PROBLEM_PAGE}/comentarios/{number}/editar");
    let long = "a".repeat(2_001);
    let too_long_to_travel = "a".repeat(30_000);

    for (text, answer) in [
        ("+", "comentario-vacio&text=%20".to_owned()),
        ("", "comentario-vacio".to_owned()),
        (long.as_str(), format!("comentario-largo&text={long}")),
        (
            too_long_to_travel.as_str(),
            "comentario-largo&incompleto=1".to_owned(),
        ),
    ] {
        let refused = send_comment_edit_as(&pool, &ana, number, &format!("text={text}")).await;

        assert_sent_to(&refused, &format!("{edit_page}?error={answer}"));
    }
    assert_untouched(&pool, number, "En la tercera.").await;
    let longest = format!("text={}", "a".repeat(2_000));
    send_comment_edit_as(&pool, &ana, number, &longest).await;
    assert_eq!(stored(&pool, number).await.0.unwrap().len(), 2_000);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn an_edit_sent_while_the_comment_is_being_hidden_is_refused(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let number = with_comment(&pool, &ana, PROBLEM, "¿Dónde?").await;
    let mut held = pool.begin().await.unwrap();
    lock_comment(&mut held, number).await;

    let edit = send_comment_edit_as(&pool, &ana, number, "text=Ya+no.");
    let hide = async {
        until_a_statement_waits(&pool).await;
        write_comment_hide(&mut *held, number).await;
        held.commit().await.unwrap();
    };
    let (refused, ()) = tokio::join!(edit, hide);

    assert_sent_to(
        &refused,
        &format!(
            "{PROBLEM_PAGE}/comentarios/{number}/editar?error=comentario-oculto&text=Ya%20no."
        ),
    );
    assert_untouched(&pool, number, "¿Dónde?").await;
}

// Malformed, and from another site.

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_number_that_is_none_answers_404_and_another_site_403(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let number = with_comment(&pool, &ana, PROBLEM, "¿Dónde?").await;
    let cookie = Some(ana.cookie.as_str());

    let no_number = press(&pool, "/api/v1/comments/01/edit", "text=Hola", cookie).await;
    let uri = comment_edit_uri(number);
    let from_elsewhere = press_from_another_site(&pool, &uri, "text=Hola", cookie).await;

    assert_eq!(no_number.status, StatusCode::NOT_FOUND);
    assert_eq!(from_elsewhere.status, StatusCode::FORBIDDEN);
    assert_untouched(&pool, number, "¿Dónde?").await;
}
