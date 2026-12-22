//! A **Member** saying on a **Solution's** page that it addresses another **Problem** (spec #402),
//! on a freshly migrated Postgres per test: where the browser is sent, what is stored, and what
//! the read of the **Solution** tells its block.
//!
//! The rules are those of saying it on the **Problem's** page, tested in `addressing.rs` with the
//! cap and its log; here, that this way in obeys them too. Time moves by rewriting rows; nothing
//! sleeps.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use axum::http::{Method, StatusCode};
use serde_json::{Value, json};
use sqlx::PgPool;
use time::Duration;

use common::{
    LoggedIn, NewProblem, NewSolution, TestResponse, assert_sent_to, block,
    consent_to_the_notice_in_force, consent_to_the_older_notice, hide_solution, hide_the_first,
    let_statements_age, logged_in_member, press, read, say_addresses_another_as, say_addresses_as,
    send, with_logged_statements, with_problem, with_solution,
};

/// The page of the **Solution** numbered 1.
const PAGE: &str = "/soluciones/1-alertas-de-lluvia";

/// Ana, who posted the **Problems** numbered 1 to 3 and the **Solution** numbered 1 for the second
/// long ago; and José.
struct People {
    ana: LoggedIn,
    jose: LoggedIn,
}

async fn a_solution_of_the_second_problem(pool: &PgPool) -> People {
    let ana = logged_in_member(pool, "Ana").await;
    for title in ["Falta alumbrado", "No pasa el bus", "Hay baches"] {
        with_problem(pool, &ana, NewProblem::titled(title).described("Así.")).await;
    }
    let alertas = NewSolution::named("Alertas de lluvia").posted_ago(Duration::days(9));
    with_solution(pool, &ana, alertas, 2).await;
    let jose = logged_in_member(pool, "José").await;
    People { ana, jose }
}

/// `member` picks the **Problem** `problem` in the block of the **Solution** numbered 1.
async fn say(pool: &PgPool, member: &LoggedIn, problem: &str) -> TestResponse {
    say_addresses_another_as(pool, member, 1, &format!("problem={problem}")).await
}

fn assert_said(response: &TestResponse) {
    assert_sent_to(response, &format!("{PAGE}?aviso=solucion-enlazada"));
}

fn assert_back_at_the_block(response: &TestResponse, error: &str) {
    assert_sent_to(response, &format!("{PAGE}?error={error}#otro-problema"));
}

/// How many statements are stored, and how many are in the log.
async fn statements_and_log(pool: &PgPool) -> (i64, i64) {
    sqlx::query_as(
        "SELECT (SELECT count(*) FROM solution_addresses_problem),
                (SELECT count(*) FROM address_statements)",
    )
    .fetch_one(pool)
    .await
    .unwrap()
}

/// What the read of the **Solution** numbered 1 tells `reader` about saying it.
async fn addressing_for(pool: &PgPool, reader: Option<&LoggedIn>) -> Value {
    let cookie = reader.map(|reader| reader.cookie.as_str());
    let read = read(pool, "/api/v1/solutions/1", cookie).await;
    assert_eq!(read.status, StatusCode::OK);
    read.body["addressing"].clone()
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_problem_picked_on_the_solutions_page_is_listed_there_and_lists_the_solution(
    pool: PgPool,
) {
    let People { jose, .. } = a_solution_of_the_second_problem(&pool).await;

    assert_said(&say(&pool, &jose, "1").await);

    assert_eq!(statements_and_log(&pool).await, (2, 1));
    let solution = read(&pool, "/api/v1/solutions/1", None).await.body;
    assert_eq!(solution["problems"][0]["number"], 2);
    assert_eq!(solution["problems"][1]["number"], 1);
    let of_the_first = read(&pool, "/api/v1/problems/1/solutions", None).await.body;
    assert_eq!(of_the_first["solutions"][0]["number"], 1);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_problem_already_addressed_stores_nothing_new_and_a_repeat_answers_as_the_first(
    pool: PgPool,
) {
    let People { ana, jose } = a_solution_of_the_second_problem(&pool).await;

    assert_back_at_the_block(&say(&pool, &jose, "2").await, "ya-atiende&problema=2");
    assert_eq!(statements_and_log(&pool).await, (1, 0));

    assert_said(&say(&pool, &jose, "1").await);
    assert_said(&say(&pool, &jose, "1").await);
    assert_back_at_the_block(&say(&pool, &ana, "1").await, "ya-atiende&problema=1");
    let_statements_age(&pool, Duration::minutes(10)).await;
    assert_back_at_the_block(&say(&pool, &jose, "1").await, "ya-atiende&problema=1");
    assert_eq!(statements_and_log(&pool).await, (2, 1));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn no_problem_chosen_and_one_nobody_sees_come_back_to_the_block_and_store_nothing(
    pool: PgPool,
) {
    let People { ana, jose } = a_solution_of_the_second_problem(&pool).await;
    hide_the_first(&pool).await;
    let removed = press(&pool, "/api/v1/problems/3/remove", "", Some(&ana.cookie)).await;
    assert_sent_to(&removed, "/?aviso=problema-eliminado");

    for none in ["", "uno", "0", "-1"] {
        assert_back_at_the_block(&say(&pool, &jose, none).await, "problema");
    }
    let no_field = say_addresses_another_as(&pool, &jose, 1, "").await;
    assert_back_at_the_block(&no_field, "problema");
    // Hidden, told its poster the same; Removed; and one that never was.
    for (member, unseen) in [(&jose, "1"), (&ana, "1"), (&jose, "3"), (&jose, "99")] {
        let said = say(&pool, member, unseen).await;
        assert_back_at_the_block(&said, "problema-no-disponible");
    }
    assert_eq!(statements_and_log(&pool).await, (1, 0));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_solution_nobody_sees_leads_to_its_bare_number_and_is_said_of_nothing(pool: PgPool) {
    let People { ana, jose } = a_solution_of_the_second_problem(&pool).await;
    hide_solution(&pool, 1, "spam", None).await;

    for member in [&ana, &jose] {
        for problem in ["1", "99", ""] {
            assert_sent_to(&say(&pool, member, problem).await, "/soluciones/1");
        }
    }
    let unknown = say_addresses_another_as(&pool, &jose, 7, "problem=1").await;
    assert_sent_to(&unknown, "/soluciones/7");
    let no_number = say_addresses_another_as(&pool, &jose, 0, "problem=1").await;
    assert_eq!(no_number.status, StatusCode::NOT_FOUND);
    assert_eq!(statements_and_log(&pool).await, (1, 0));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn saying_it_needs_a_member_on_the_notice_in_force_who_is_not_blocked(pool: PgPool) {
    let People { jose, .. } = a_solution_of_the_second_problem(&pool).await;

    let uri = "/api/v1/solutions/1/address";
    let logged_out = send(&pool, Method::POST, uri, None).await;
    assert_sent_to(&logged_out, "/entrar?destino=otro-problema-1");
    consent_to_the_older_notice(&pool, &jose).await;
    assert_sent_to(&say(&pool, &jose, "1").await, "/privacidad/aceptar");
    consent_to_the_notice_in_force(&pool, &jose).await;
    block(&pool, &jose, "spam").await;
    assert_back_at_the_block(&say(&pool, &jose, "1").await, "bloqueado");

    assert_eq!(statements_and_log(&pool).await, (1, 0));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_cap_counts_what_was_said_on_either_page(pool: PgPool) {
    let People { ana, jose } = a_solution_of_the_second_problem(&pool).await;
    let a_minute = "limite-enlazar-minuto&minutos=1";

    say_addresses_as(&pool, &jose, 1, 1).await;
    assert_back_at_the_block(&say(&pool, &jose, "3").await, a_minute);
    assert_said(&say(&pool, &ana, "3").await);
    let on_the_problems_page = say_addresses_as(&pool, &ana, 1, 1).await;
    assert_sent_to(
        &on_the_problems_page,
        "/problemas/1-falta-alumbrado?error=ya-atiende&solucion=1#proponer",
    );
    assert_eq!(statements_and_log(&pool).await, (3, 2));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_sixth_of_a_first_day_is_refused_with_its_wait(pool: PgPool) {
    let People { jose, .. } = a_solution_of_the_second_problem(&pool).await;
    with_logged_statements(&pool, &jose, 5, Duration::minutes(3 * 60 + 30)).await;

    let said = say(&pool, &jose, "1").await;

    assert_back_at_the_block(&said, "limite-enlazar-primer-dia&horas=21");
    assert_eq!(statements_and_log(&pool).await, (1, 5));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_read_tells_a_member_whether_they_may_say_it_and_nobody_else(pool: PgPool) {
    let People { ana, jose } = a_solution_of_the_second_problem(&pool).await;
    let open = json!({ "refusal": null, "wait": null });

    assert_eq!(addressing_for(&pool, None).await, Value::Null);
    assert_eq!(addressing_for(&pool, Some(&jose)).await, open);
    say(&pool, &jose, "1").await;
    assert_eq!(
        addressing_for(&pool, Some(&jose)).await,
        json!({ "refusal": "perMinute", "wait": { "minutes": 1 } })
    );
    assert_eq!(addressing_for(&pool, Some(&ana)).await, open);
    block(&pool, &jose, "spam").await;
    assert_eq!(
        addressing_for(&pool, Some(&jose)).await,
        json!({ "refusal": "blocked", "wait": null })
    );
    hide_solution(&pool, 1, "spam", None).await;
    assert_eq!(addressing_for(&pool, Some(&ana)).await, Value::Null);
}
