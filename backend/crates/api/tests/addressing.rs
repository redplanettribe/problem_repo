//! A **Member** saying that a **Solution** already on the site addresses another **Problem**, and
//! undoing it, on a freshly migrated Postgres per test with the sample **Repositories** in the
//! hosts' place: the first step recognising the **Repository**, what the second step shows, the
//! cap on statements and its log, who may undo one, and what a **Problem's** **Solutions** say of
//! all that.
//!
//! Posting a **Solution** is in `posting_solutions.rs`. Time moves by rewriting rows; nothing
//! sleeps. What these leave in the logs is in `solution_logging.rs`.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use api::{MemberToBlock, block_by_username};
use axum::body::Body;
use axum::http::{Method, StatusCode, header};
use serde_json::{Value, json};
use sqlx::PgPool;

use common::{
    LoggedIn, NODE_PEER, Site, TestResponse, empty_store, from_the_site, hide_the_first,
    logged_in_member, percent_encoded, send, until_a_statement_waits,
};

/// A sample **Repository** (CONTRIBUTING.md) renamed since, by its old path and its new one.
const OLD_NAME: &str = "https://github.com/minka-ec/lluvia-quito";
const NEW_NAME: &str = "https://github.com/minka-ec/alertas-de-lluvia";

/// The pages of the **Problems** numbered 1 and 2.
const FIRST_PAGE: &str = "/problemas/1-falta-alumbrado-en-el-parque";
const SECOND_PAGE: &str = "/problemas/2-no-pasa-el-bus";

/// Ana, who posted two **Problems** and the **Solution** numbered 1, [`NEW_NAME`], for the second
/// of them long ago; and José.
struct People {
    ana: LoggedIn,
    jose: LoggedIn,
}

async fn a_solution_of_the_second_problem(pool: &PgPool) -> People {
    let ana = logged_in_member(pool, "Ana").await;
    for title in ["Falta alumbrado en el parque", "No pasa el bus"] {
        sqlx::query("INSERT INTO problems (title, description, posted_by) VALUES ($1, 'Así.', $2)")
            .bind(title)
            .bind(ana.member.id().as_uuid())
            .execute(pool)
            .await
            .unwrap();
    }
    sqlx::query(
        "INSERT INTO solutions (host, host_repository_id, path, licence, name, description,
                                posted_by, created_at, updated_at)
         VALUES ('github.com', 900000003, 'minka-ec/alertas-de-lluvia', 'MIT',
                 'Alertas de lluvia', 'Avisa antes de que llueva.', $1,
                 now() - interval '9 days', now() - interval '9 days')",
    )
    .bind(ana.member.id().as_uuid())
    .execute(pool)
    .await
    .unwrap();
    let jose = logged_in_member(pool, "José").await;
    let people = People { ana, jose };
    say_directly(pool, &people.ana, 2, "9 days").await;
    people
}

/// Stores that `member` said, `ago` (Postgres syntax), that the **Solution** numbered 1 addresses
/// the **Problem** numbered `problem`, and logs nothing.
async fn say_directly(pool: &PgPool, member: &LoggedIn, problem: i64, ago: &str) {
    sqlx::query(
        "INSERT INTO solution_addresses_problem (solution_id, problem_id, said_by, said_at)
         SELECT solutions.id, problems.id, $1, now() - $3::interval
         FROM solutions, problems WHERE solutions.number = 1 AND problems.number = $2",
    )
    .bind(member.member.id().as_uuid())
    .bind(problem)
    .bind(ago)
    .execute(pool)
    .await
    .unwrap();
}

async fn run(pool: &PgPool, statement: &'static str) {
    sqlx::query(statement).execute(pool).await.unwrap();
}

/// `member` posts the form `body` to `path` under the **Problems'** routes.
async fn press_with(pool: &PgPool, member: &LoggedIn, path: &str, body: String) -> TestResponse {
    let request = from_the_site(Method::POST, &format!("/api/v1/problems/{path}"))
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .header(header::COOKIE, &member.cookie)
        .body(Body::from(body))
        .unwrap();
    Site::new(pool).send_from(NODE_PEER, request).await
}

/// `member` presses a button with no fields.
async fn press(pool: &PgPool, member: &LoggedIn, path: &str) -> TestResponse {
    press_with(pool, member, path, String::new()).await
}

/// `member` says that the **Solution** numbered 1 addresses the **Problem** numbered 1.
async fn say(pool: &PgPool, member: &LoggedIn) -> TestResponse {
    press(pool, member, "1/solutions/1/address").await
}

/// `member` undoes it.
async fn withdraw(pool: &PgPool, member: &LoggedIn) -> TestResponse {
    press(pool, member, "1/solutions/1/withdraw").await
}

/// `member` takes the first step with `repository` on the **Problem** numbered `problem`.
async fn check(pool: &PgPool, member: &LoggedIn, problem: i64, repository: &str) -> TestResponse {
    let body = format!("repository={}", percent_encoded(repository));
    press_with(pool, member, &format!("{problem}/solutions/check"), body).await
}

/// What the second step of proposing `repository` for the **Problem** numbered 1 shows `member`.
async fn proposal(pool: &PgPool, member: &LoggedIn, repository: &str) -> Value {
    let uri = format!(
        "/api/v1/problems/1/solutions/proposal?repository={}",
        percent_encoded(repository)
    );
    let read = send(pool, Method::GET, &uri, Some(&member.cookie)).await;
    assert_eq!(read.status, StatusCode::OK);
    read.body
}

/// The **Solutions** of the **Problem** numbered `problem`, as `reader` is answered.
async fn solutions_of(pool: &PgPool, problem: i64, reader: Option<&LoggedIn>) -> Value {
    let uri = format!("/api/v1/problems/{problem}/solutions");
    let read = send(
        pool,
        Method::GET,
        &uri,
        reader.map(|reader| reader.cookie.as_str()),
    )
    .await;
    assert_eq!(read.status, StatusCode::OK);
    read.body
}

/// Whether `reader` may undo that the first **Solution** listed addresses the **Problem** numbered
/// `problem`.
async fn may_withdraw(pool: &PgPool, problem: i64, reader: Option<&LoggedIn>) -> Value {
    solutions_of(pool, problem, reader).await["solutions"][0]["mayWithdraw"].clone()
}

/// How many statements are stored, and how many are in the log.
async fn stored(pool: &PgPool) -> (i64, i64) {
    sqlx::query_as(
        "SELECT (SELECT count(*) FROM solution_addresses_problem),
                (SELECT count(*) FROM address_statements)",
    )
    .fetch_one(pool)
    .await
    .unwrap()
}

/// Logs `count` statements `member` made `ago` (Postgres syntax), each withdrawn since.
async fn with_logged(pool: &PgPool, member: &LoggedIn, count: i32, ago: &str) {
    sqlx::query(
        "INSERT INTO address_statements (member_id, said_at)
         SELECT $1, now() - $3::interval FROM generate_series(1, $2)",
    )
    .bind(member.member.id().as_uuid())
    .bind(count)
    .bind(ago)
    .execute(pool)
    .await
    .unwrap();
}

/// Stores `count` **Solutions** `member` posted `ago` (Postgres syntax).
async fn with_solutions(pool: &PgPool, member: &LoggedIn, count: i32, ago: &str) {
    sqlx::query(
        "INSERT INTO solutions (host, host_repository_id, path, name, description, posted_by,
                                created_at, updated_at)
         SELECT 'github.com', n, 'otra/' || n, 'Otra', 'Así.', $1, now() - $3::interval,
                now() - $3::interval
         FROM generate_series(1, $2) AS n",
    )
    .bind(member.member.id().as_uuid())
    .bind(count)
    .bind(ago)
    .execute(pool)
    .await
    .unwrap();
}

async fn end_the_first_day(pool: &PgPool) {
    run(
        pool,
        "UPDATE members SET consented_at = consented_at - interval '2 days'",
    )
    .await;
}

async fn block_jose(pool: &PgPool) {
    let block = MemberToBlock::read("jose", "spam", None).unwrap();
    block_by_username(pool, &common::block_list_key(), &block)
        .await
        .unwrap();
}

fn assert_sent_to(response: &TestResponse, location: &str) {
    assert_eq!(response.status, StatusCode::SEE_OTHER);
    assert_eq!(response.header(header::LOCATION), location);
}

fn assert_said(response: &TestResponse) {
    assert_sent_to(response, &format!("{FIRST_PAGE}?aviso=solucion-enlazada"));
}

fn assert_withdrawn(response: &TestResponse) {
    assert_sent_to(
        response,
        &format!("{FIRST_PAGE}?aviso=solucion-desenlazada"),
    );
}

/// The browser is back at the block of the first **Problem's** page with `error`.
fn assert_back_at_the_block(response: &TestResponse, error: &str) {
    assert_sent_to(response, &format!("{FIRST_PAGE}?error={error}#proponer"));
}

// The first step, and what the second shows.

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_repository_the_problem_already_lists_is_answered_with_its_solution_and_nothing_stored(
    pool: PgPool,
) {
    let People { jose, .. } = a_solution_of_the_second_problem(&pool).await;

    for name in [OLD_NAME, NEW_NAME] {
        let response = check(&pool, &jose, 2, name).await;

        assert_sent_to(
            &response,
            &format!("{SECOND_PAGE}?error=ya-atiende&solucion=1#proponer"),
        );
    }
    assert_eq!(stored(&pool).await, (1, 0));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_solution_of_another_problem_leads_to_step_two_which_shows_it_by_either_name(
    pool: PgPool,
) {
    let People { jose, .. } = a_solution_of_the_second_problem(&pool).await;
    // Posted before its Repository was renamed, so only the host's numeric id still matches.
    run(&pool, "UPDATE solutions SET path = 'minka-ec/lluvia-quito'").await;

    for name in [OLD_NAME, NEW_NAME] {
        let checked = check(&pool, &jose, 1, name).await;
        assert_sent_to(
            &checked,
            &format!(
                "{FIRST_PAGE}/proponer?repositorio=https%3A%2F%2Fgithub.com%2Fminka-ec%2Falertas-de-lluvia"
            ),
        );
        assert_eq!(
            proposal(&pool, &jose, name).await,
            json!({
                "refusal": null,
                "repository": {
                    "host": "github.com",
                    "path": "minka-ec/alertas-de-lluvia",
                    "licence": "MIT",
                },
                "solution": {
                    "number": 1,
                    "name": "Alertas de lluvia",
                    "slug": "alertas-de-lluvia",
                    "excerpt": "Avisa antes de que llueva.",
                },
            })
        );
    }
    assert_eq!(stored(&pool).await, (1, 0));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_hidden_solution_is_not_available_at_any_step_even_to_its_poster(pool: PgPool) {
    let People { ana, jose } = a_solution_of_the_second_problem(&pool).await;
    run(
        &pool,
        "UPDATE solutions SET hidden_at = now(), hidden_reason = 'spam'",
    )
    .await;

    for member in [&ana, &jose] {
        let checked = check(&pool, member, 1, NEW_NAME).await;
        assert_back_at_the_block(&checked, "solucion-no-disponible");
        assert_eq!(
            proposal(&pool, member, NEW_NAME).await,
            json!({ "refusal": "solucion-no-disponible", "repository": null, "solution": null })
        );
        let said = say(&pool, member).await;
        assert_back_at_the_block(&said, "solucion-no-disponible");
    }
    assert_eq!(stored(&pool).await, (1, 0));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn step_two_opened_again_once_it_is_said_names_the_solution_that_already_addresses_it(
    pool: PgPool,
) {
    let People { jose, .. } = a_solution_of_the_second_problem(&pool).await;
    check(&pool, &jose, 1, NEW_NAME).await;
    say(&pool, &jose).await;

    let again = proposal(&pool, &jose, NEW_NAME).await;

    assert_eq!(again["refusal"], "ya-atiende");
    assert_eq!(again["repository"], Value::Null);
    assert_eq!(again["solution"]["number"], 1);
}

// Saying it.

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_solution_said_to_address_another_problem_is_on_both_and_nobody_reads_who_said_it(
    pool: PgPool,
) {
    let People { ana, jose } = a_solution_of_the_second_problem(&pool).await;

    assert_said(&say(&pool, &jose).await);

    let said: (uuid::Uuid, bool) = sqlx::query_as(
        "SELECT said_by, said_at > now() - interval '1 minute' FROM solution_addresses_problem
         WHERE problem_id = (SELECT id FROM problems WHERE number = 1)",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(said, (jose.member.id().as_uuid(), true));
    assert_eq!(stored(&pool).await, (2, 1));
    let one = send(&pool, Method::GET, "/api/v1/solutions/1", Some(&ana.cookie)).await;
    let problems: Vec<_> = one.body["problems"]
        .as_array()
        .unwrap()
        .iter()
        .map(|problem| problem["number"].as_i64().unwrap())
        .collect();
    assert_eq!(problems, [2, 1]);
    let reads = [
        one.body,
        solutions_of(&pool, 1, Some(&ana)).await,
        solutions_of(&pool, 2, None).await,
    ];
    for read in &reads[1..] {
        assert_eq!(read["solutions"][0]["number"], 1);
    }
    let jose_id = jose.member.id().as_uuid().to_string();
    for read in reads.map(|read| read.to_string()) {
        assert!(!read.contains("José") && !read.contains(&jose_id), "{read}");
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_repeat_within_10_minutes_answers_as_the_first_did_and_later_it_already_addresses_it(
    pool: PgPool,
) {
    let People { ana, jose } = a_solution_of_the_second_problem(&pool).await;

    let first = say(&pool, &jose).await;
    let by_another = say(&pool, &ana).await;
    run(
        &pool,
        "UPDATE solution_addresses_problem SET said_at = said_at - interval '9 minutes'",
    )
    .await;
    let repeat = say(&pool, &jose).await;
    run(
        &pool,
        "UPDATE solution_addresses_problem SET said_at = said_at - interval '1 minute'",
    )
    .await;
    let later = say(&pool, &jose).await;

    assert_said(&first);
    assert_said(&repeat);
    for response in [by_another, later] {
        assert_back_at_the_block(&response, "ya-atiende&solucion=1");
    }
    assert_eq!(stored(&pool).await, (2, 1));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn one_button_pressed_twice_at_once_stores_one_statement_and_two_successes(pool: PgPool) {
    let People { jose, .. } = a_solution_of_the_second_problem(&pool).await;

    let (one, other) = tokio::join!(say(&pool, &jose), say(&pool, &jose));

    assert_said(&one);
    assert_said(&other);
    assert_eq!(stored(&pool).await, (2, 1));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn two_members_saying_it_at_once_store_one_statement(pool: PgPool) {
    let People { ana, jose } = a_solution_of_the_second_problem(&pool).await;

    let (one, other) = tokio::join!(say(&pool, &ana), say(&pool, &jose));

    let mut sent_to = [one, other].map(|response| response.header(header::LOCATION).to_owned());
    sent_to.sort();
    assert_eq!(
        sent_to,
        [
            format!("{FIRST_PAGE}?aviso=solucion-enlazada"),
            format!("{FIRST_PAGE}?error=ya-atiende&solucion=1#proponer"),
        ]
    );
    assert_eq!(stored(&pool).await, (2, 1));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn saying_it_needs_a_member_who_may_write_and_a_problem_and_a_solution_anyone_can_see(
    pool: PgPool,
) {
    let People { ana, jose } = a_solution_of_the_second_problem(&pool).await;

    let logged_out = from_the_site(Method::POST, "/api/v1/problems/1/solutions/1/address")
        .body(Body::empty())
        .unwrap();
    let logged_out = Site::new(&pool).send_from(NODE_PEER, logged_out).await;
    run(
        &pool,
        "UPDATE members SET consent_version = consent_version - 1",
    )
    .await;
    let on_an_older_notice = say(&pool, &jose).await;
    run(
        &pool,
        "UPDATE members SET consent_version = consent_version + 1",
    )
    .await;
    let no_solution = press(&pool, &jose, "1/solutions/7/address").await;
    let no_problem = press(&pool, &jose, "7/solutions/1/address").await;
    block_jose(&pool).await;
    let while_blocked = say(&pool, &jose).await;
    hide_the_first(&pool).await;
    let hidden_from_its_poster = say(&pool, &ana).await;

    assert_sent_to(&logged_out, "/entrar?destino=solucion-para-1");
    assert_sent_to(&on_an_older_notice, "/privacidad/aceptar");
    assert_back_at_the_block(&no_solution, "solucion-no-disponible");
    assert_sent_to(&no_problem, "/problemas/7");
    assert_back_at_the_block(&while_blocked, "bloqueado");
    assert_sent_to(&hidden_from_its_poster, "/problemas/1");
    for path in [
        "uno/solutions/1/address",
        "1/solutions/uno/address",
        "1/solutions/0/withdraw",
    ] {
        let no_number = press(&pool, &ana, path).await;
        assert_eq!(no_number.status, StatusCode::NOT_FOUND, "{path}");
    }
    assert_eq!(stored(&pool).await, (1, 0));
}

// The cap on statements.

/// José, with `logged` statements made `ago`, says one more, which is stored; then undoes it, and
/// `passing` later both steps refuse him with `error`.
async fn assert_one_more_is_the_last(
    pool: &PgPool,
    jose: &LoggedIn,
    (logged, ago): (i32, &str),
    passing: &str,
    error: &str,
) {
    with_logged(pool, jose, logged, ago).await;

    assert_said(&say(pool, jose).await);
    assert_withdrawn(&withdraw(pool, jose).await);
    sqlx::query("UPDATE address_statements SET said_at = said_at - $1::interval")
        .bind(passing)
        .execute(pool)
        .await
        .unwrap();

    assert_back_at_the_block(&check(pool, jose, 1, NEW_NAME).await, error);
    assert_back_at_the_block(&say(pool, jose).await, error);
    assert_eq!(stored(pool).await, (1, i64::from(logged) + 1));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_member_says_one_a_minute_and_one_undone_still_counts(pool: PgPool) {
    let People { jose, .. } = a_solution_of_the_second_problem(&pool).await;
    let error = "limite-enlazar-minuto&minutos=1";

    assert_one_more_is_the_last(&pool, &jose, (1, "61 seconds"), "30 seconds", error).await;
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_fifth_of_a_first_day_is_said_and_the_sixth_refused(pool: PgPool) {
    let People { jose, .. } = a_solution_of_the_second_problem(&pool).await;
    let error = "limite-enlazar-primer-dia&horas=21";

    assert_one_more_is_the_last(&pool, &jose, (4, "3 hours 30 minutes"), "2 minutes", error).await;
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_tenth_of_a_day_is_said_and_the_eleventh_refused(pool: PgPool) {
    let People { jose, .. } = a_solution_of_the_second_problem(&pool).await;
    end_the_first_day(&pool).await;
    let error = "limite-enlazar-diario&horas=21";

    assert_one_more_is_the_last(&pool, &jose, (9, "3 hours 30 minutes"), "2 minutes", error).await;
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn posting_a_solution_logs_no_statement_and_no_posting_cap_stops_one(pool: PgPool) {
    let People { jose, .. } = a_solution_of_the_second_problem(&pool).await;
    let new = "https://github.com/minka-ec/mapa-basura";
    check(&pool, &jose, 2, new).await;
    let form = format!(
        "repository={}&name=Mapa&description=Muestra.",
        percent_encoded(new)
    );

    let posted = press_with(&pool, &jose, "2/solutions", form).await;
    let logged_by_posting = stored(&pool).await;
    let checked = check(&pool, &jose, 1, NEW_NAME).await;

    assert_sent_to(&posted, &format!("{SECOND_PAGE}?aviso=solucion-publicada"));
    assert_eq!(logged_by_posting, (2, 0));
    assert!(checked.header(header::LOCATION).contains("/proponer?"));
    assert_said(&say(&pool, &jose).await);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn two_statements_at_once_do_not_both_take_a_members_last_place(pool: PgPool) {
    let People { jose, .. } = a_solution_of_the_second_problem(&pool).await;
    run(
        &pool,
        "INSERT INTO problems (title, description) VALUES ('Otro', 'Así.')",
    )
    .await;
    // Held as a statement holds it, so both arrive before either is judged.
    let mut held = pool.begin().await.unwrap();
    sqlx::query("SELECT 1 FROM members WHERE id = $1 FOR NO KEY UPDATE")
        .bind(jose.member.id().as_uuid())
        .execute(&mut *held)
        .await
        .unwrap();

    let (one, other, ()) = tokio::join!(
        say(&pool, &jose),
        press(&pool, &jose, "3/solutions/1/address"),
        async {
            until_a_statement_waits(&pool).await;
            held.commit().await.unwrap();
        }
    );

    let refused = [one, other]
        .iter()
        .filter(|response| {
            response
                .header(header::LOCATION)
                .contains("limite-enlazar-minuto")
        })
        .count();
    assert_eq!(refused, 1);
    assert_eq!(stored(&pool).await, (2, 1));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_hourly_cleanup_prunes_the_log_after_a_day_and_keeps_every_statement(pool: PgPool) {
    let People { jose, .. } = a_solution_of_the_second_problem(&pool).await;
    with_logged(&pool, &jose, 3, "24 hours 1 minute").await;
    with_logged(&pool, &jose, 2, "23 hours 59 minutes").await;

    api::clean_up(&pool, &empty_store(), &common::block_list_key())
        .await
        .unwrap();

    assert_eq!(stored(&pool).await, (1, 2));
}

// Undoing it.

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn only_who_said_it_undoes_it_and_the_read_tells_them_so(pool: PgPool) {
    let People { ana, jose } = a_solution_of_the_second_problem(&pool).await;
    say(&pool, &jose).await;

    for (reader, may) in [(Some(&jose), true), (Some(&ana), false), (None, false)] {
        assert_eq!(may_withdraw(&pool, 1, reader).await, may);
    }
    let by_another = withdraw(&pool, &ana).await;
    assert_sent_to(&by_another, &format!("{FIRST_PAGE}?error=desenlazar-ajena"));
    assert_eq!(stored(&pool).await, (2, 1));

    assert_withdrawn(&withdraw(&pool, &jose).await);
    assert_withdrawn(&withdraw(&pool, &jose).await);

    assert_eq!(solutions_of(&pool, 1, None).await["solutions"], json!([]));
    assert_eq!(
        solutions_of(&pool, 2, None).await["solutions"][0]["number"],
        1
    );
    assert_eq!(stored(&pool).await, (1, 1));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_last_statement_of_a_solution_stays_and_one_about_a_hidden_problem_counts(
    pool: PgPool,
) {
    let People { ana, .. } = a_solution_of_the_second_problem(&pool).await;
    let of_the_second = "2/solutions/1/withdraw";

    assert_eq!(may_withdraw(&pool, 2, Some(&ana)).await, false);
    let last = press(&pool, &ana, of_the_second).await;
    assert_sent_to(&last, &format!("{SECOND_PAGE}?error=desenlazar-ultima"));
    assert_eq!(stored(&pool).await, (1, 0));

    // The other statement is about a Hidden Problem, so this one is not the last.
    say_directly(&pool, &ana, 1, "1 day").await;
    hide_the_first(&pool).await;
    assert_eq!(may_withdraw(&pool, 2, Some(&ana)).await, true);
    let one_of_two = press(&pool, &ana, of_the_second).await;
    assert_sent_to(
        &one_of_two,
        &format!("{SECOND_PAGE}?aviso=solucion-desenlazada"),
    );
    assert_eq!(stored(&pool).await, (1, 0));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn two_statements_withdrawn_at_once_leave_the_solution_one(pool: PgPool) {
    let People { ana, jose } = a_solution_of_the_second_problem(&pool).await;
    say_directly(&pool, &jose, 1, "1 day").await;
    // Held as a withdrawal holds it, so both arrive before either counts.
    let mut held = pool.begin().await.unwrap();
    sqlx::query("SELECT 1 FROM solutions FOR NO KEY UPDATE")
        .execute(&mut *held)
        .await
        .unwrap();

    let (one, other, ()) = tokio::join!(
        withdraw(&pool, &jose),
        press(&pool, &ana, "2/solutions/1/withdraw"),
        async {
            until_a_statement_waits(&pool).await;
            held.commit().await.unwrap();
        }
    );

    let refused = [one, other]
        .iter()
        .filter(|response| {
            response
                .header(header::LOCATION)
                .ends_with("error=desenlazar-ultima")
        })
        .count();
    assert_eq!(refused, 1);
    assert_eq!(stored(&pool).await, (1, 0));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_blocked_member_and_one_on_an_older_notice_undo_their_own(pool: PgPool) {
    let People { jose, .. } = a_solution_of_the_second_problem(&pool).await;
    say_directly(&pool, &jose, 1, "1 day").await;
    run(
        &pool,
        "UPDATE members SET consent_version = consent_version - 1",
    )
    .await;
    assert_withdrawn(&withdraw(&pool, &jose).await);
    assert_eq!(stored(&pool).await, (1, 0));

    run(
        &pool,
        "UPDATE members SET consent_version = consent_version + 1",
    )
    .await;
    say_directly(&pool, &jose, 1, "1 day").await;
    block_jose(&pool).await;
    assert_eq!(may_withdraw(&pool, 1, Some(&jose)).await, true);
    assert_withdrawn(&withdraw(&pool, &jose).await);
    assert_eq!(stored(&pool).await, (1, 0));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn undoing_what_a_hidden_or_removed_solution_addresses_is_not_available_to_a_blocked_member_too(
    pool: PgPool,
) {
    let People { jose, .. } = a_solution_of_the_second_problem(&pool).await;
    say_directly(&pool, &jose, 1, "1 day").await;
    let gone = format!("{FIRST_PAGE}?error=desenlazar-no-disponible");

    run(
        &pool,
        "UPDATE solutions SET hidden_at = now(), hidden_reason = 'spam'",
    )
    .await;
    assert_sent_to(&withdraw(&pool, &jose).await, &gone);
    block_jose(&pool).await;
    assert_sent_to(&withdraw(&pool, &jose).await, &gone);
    assert_eq!(stored(&pool).await, (2, 0));

    run(&pool, "DELETE FROM solutions").await;
    assert_sent_to(&withdraw(&pool, &jose).await, &gone);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn nothing_is_undone_logged_out_nor_where_the_problem_or_the_solution_is_not_seen(
    pool: PgPool,
) {
    let People { ana, jose } = a_solution_of_the_second_problem(&pool).await;
    say_directly(&pool, &ana, 1, "1 day").await;
    let logged_out = from_the_site(Method::POST, "/api/v1/problems/1/solutions/1/withdraw")
        .body(Body::empty())
        .unwrap();

    let logged_out = Site::new(&pool).send_from(NODE_PEER, logged_out).await;
    let no_solution = press(&pool, &jose, "1/solutions/7/withdraw").await;
    hide_the_first(&pool).await;
    let may = may_withdraw(&pool, 1, Some(&ana)).await;
    let on_a_hidden_problem = withdraw(&pool, &ana).await;

    assert_sent_to(&logged_out, "/entrar?destino=solucion-para-1");
    assert_sent_to(
        &no_solution,
        &format!("{FIRST_PAGE}?error=desenlazar-no-disponible"),
    );
    assert_eq!(may, false);
    assert_sent_to(&on_a_hidden_problem, "/problemas/1");
    assert_eq!(stored(&pool).await, (2, 0));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn what_a_member_said_stays_once_they_left_and_their_log_goes(pool: PgPool) {
    let People { ana, jose } = a_solution_of_the_second_problem(&pool).await;
    say(&pool, &jose).await;

    let leave = from_the_site(Method::POST, "/api/v1/me/leave")
        .header(header::COOKIE, &jose.cookie)
        .body(Body::empty())
        .unwrap();
    Site::new(&pool).send_from(NODE_PEER, leave).await;

    assert_eq!(stored(&pool).await, (2, 0));
    let by_another = withdraw(&pool, &ana).await;
    assert_sent_to(&by_another, &format!("{FIRST_PAGE}?error=desenlazar-ajena"));
}

// What the block that proposes a Solution is told.

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_block_closes_only_once_both_caps_are_reached_and_says_the_first_to_open(pool: PgPool) {
    let People { jose, .. } = a_solution_of_the_second_problem(&pool).await;
    let open = json!({ "refusal": null, "wait": null });

    with_solutions(&pool, &jose, 2, "3 hours 30 minutes").await;
    assert_eq!(
        solutions_of(&pool, 1, Some(&jose)).await["proposing"],
        open,
        "only posting is closed"
    );
    with_logged(&pool, &jose, 5, "5 hours 30 minutes").await;
    assert_eq!(
        solutions_of(&pool, 1, Some(&jose)).await["proposing"],
        json!({ "refusal": "statementsFirstDay", "wait": { "hours": 19 } })
    );
    run(
        &pool,
        "UPDATE address_statements SET said_at = now() - interval '2 hours'",
    )
    .await;
    assert_eq!(
        solutions_of(&pool, 1, Some(&jose)).await["proposing"],
        json!({ "refusal": "firstDay", "wait": { "hours": 21 } })
    );
    run(&pool, "DELETE FROM solutions WHERE number > 1").await;
    assert_eq!(
        solutions_of(&pool, 1, Some(&jose)).await["proposing"],
        open,
        "only saying it is closed"
    );
}
