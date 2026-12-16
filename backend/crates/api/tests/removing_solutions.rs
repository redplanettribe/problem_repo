//! A **Member** removing a **Solution** they posted, on a freshly migrated Postgres per test with
//! the sample **Repositories** in the hosts' place: the form route, where it sends the browser,
//! that the reads no longer have the **Solution**, that its **Repository** is free again, and the
//! record that only the table shows. Then what the record is for, the posting caps and the hourly
//! cleanup; and what removing a **Problem** does to its **Solutions**, with the counts each kind's
//! confirmation page shows.
//!
//! Time moves by rewriting the timestamps; nothing sleeps. What a removal leaves in the logs is in
//! `solution_logging.rs`.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use api::{MemberToBlock, block_by_username};
use axum::body::Body;
use axum::http::{Method, Request, StatusCode, header};
use serde_json::{Value, json};
use sqlx::PgPool;

use common::{
    LoggedIn, NODE_PEER, Site, TestResponse, from_the_site, hide_the_first, logged_in_member,
    percent_encoded, send, until_a_statement_waits,
};

const FORM: &str = "application/x-www-form-urlencoded";

/// Where the browser is sent once the **Solution** is removed.
const REMOVED: &str = "/?aviso=solucion-eliminada";

/// Two sample **Repositories** (CONTRIBUTING.md).
const MAP: &str = "https://github.com/minka-ec/mapa-basura";
const CUTS: &str = "https://codeberg.org/minka-ec/cortes-de-agua";

/// The **Problems** numbered 1, 2 and 3, posted by Ana long ago.
const TITLES: [&str; 3] = ["Falta alumbrado en el parque", "No pasa el bus", "Sin agua"];

/// Ana, who posted the [`TITLES`], and José, who posted [`MAP`] for the first of them an hour ago,
/// the **Solution** numbered 1.
struct People {
    ana: LoggedIn,
    jose: LoggedIn,
}

async fn joses_solution_of_anas_problem(pool: &PgPool) -> People {
    let ana = logged_in_member(pool, "Ana").await;
    for title in TITLES {
        sqlx::query(
            "INSERT INTO problems (title, description, posted_by, created_at)
             VALUES ($1, 'Así.', $2, now() - interval '9 days')",
        )
        .bind(title)
        .bind(ana.member.id().as_uuid())
        .execute(pool)
        .await
        .unwrap();
    }
    let jose = logged_in_member(pool, "José").await;
    let posted = propose(pool, &jose, 1, MAP).await;
    assert!(
        posted
            .header(header::LOCATION)
            .ends_with("?aviso=solucion-publicada")
    );
    run(
        pool,
        "UPDATE solutions SET created_at = created_at - interval '1 hour'",
    )
    .await;
    People { ana, jose }
}

async fn run(pool: &PgPool, statement: &'static str) {
    sqlx::query(statement).execute(pool).await.unwrap();
}

/// `member` posts the form `body` to `uri`.
async fn press(pool: &PgPool, member: &LoggedIn, uri: &str, body: String) -> TestResponse {
    let request = from_the_site(Method::POST, uri)
        .header(header::CONTENT_TYPE, FORM)
        .header(header::COOKIE, &member.cookie)
        .body(Body::from(body))
        .unwrap();
    Site::new(pool).send_from(NODE_PEER, request).await
}

/// `member` takes both steps of proposing `repository` for the **Problem** numbered `problem`,
/// and is answered by the second.
async fn propose(pool: &PgPool, member: &LoggedIn, problem: i64, repository: &str) -> TestResponse {
    let uri = format!("/api/v1/problems/{problem}/solutions");
    let form = format!(
        "repository={}&name=Mapa+de+la+basura&description=Muestra+el+camino.",
        percent_encoded(repository)
    );
    press(pool, member, &format!("{uri}/check"), form.clone()).await;
    press(pool, member, &uri, form).await
}

/// `member` says that the **Solution** numbered `solution` addresses the **Problem** numbered
/// `problem`.
async fn say(pool: &PgPool, member: &LoggedIn, solution: i64, problem: i64) {
    let uri = format!("/api/v1/problems/{problem}/solutions/{solution}/address");
    let said = press(pool, member, &uri, String::new()).await;
    assert!(
        said.header(header::LOCATION)
            .ends_with("?aviso=solucion-enlazada")
    );
}

/// `member` presses "Sí, eliminar" on the **Solution** numbered 1.
async fn remove(pool: &PgPool, member: &LoggedIn) -> TestResponse {
    press(pool, member, "/api/v1/solutions/1/remove", String::new()).await
}

/// `member` presses "Sí, eliminar" on the **Problem** numbered 1.
async fn remove_the_problem(pool: &PgPool, member: &LoggedIn) {
    let removed = press(pool, member, "/api/v1/problems/1/remove", String::new()).await;
    assert_sent_to(&removed, "/?aviso=problema-eliminado");
}

async fn read(pool: &PgPool, uri: &str, reader: Option<&LoggedIn>) -> TestResponse {
    let cookie = reader.map(|reader| reader.cookie.as_str());
    send(pool, Method::GET, uri, cookie).await
}

/// The numbers of the **Solutions** the **Problem** numbered `problem` lists, and how many its own
/// read counts, as `reader` is answered.
async fn solutions_of(pool: &PgPool, problem: i64, reader: Option<&LoggedIn>) -> (Vec<i64>, i64) {
    let uri = format!("/api/v1/problems/{problem}");
    let list = read(pool, &format!("{uri}/solutions"), reader).await;
    let numbers = list.body["solutions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|solution| solution["number"].as_i64().unwrap())
        .collect();
    let problem = read(pool, &uri, reader).await;
    (numbers, problem.body["solutionCount"].as_i64().unwrap())
}

/// The numbers of the **Problems** the **Solution** numbered 1 addresses, and how many its read
/// counts, as `reader` is answered.
async fn problems_of(pool: &PgPool, reader: Option<&LoggedIn>) -> (Vec<i64>, i64) {
    let solution = read(pool, "/api/v1/solutions/1", reader).await;
    assert_eq!(solution.status, StatusCode::OK);
    let numbers = solution.body["problems"]
        .as_array()
        .unwrap()
        .iter()
        .map(|problem| problem["number"].as_i64().unwrap())
        .collect();
    (numbers, solution.body["problemCount"].as_i64().unwrap())
}

fn assert_sent_to(response: &TestResponse, location: &str) {
    assert_eq!(response.status, StatusCode::SEE_OTHER);
    assert_eq!(response.header(header::LOCATION), location);
}

/// Every record of a removal, each as one JSON object of its columns, in order of number.
async fn records(pool: &PgPool) -> Vec<Value> {
    sqlx::query_scalar("SELECT to_jsonb(removed_posts) FROM removed_posts ORDER BY number")
        .fetch_all(pool)
        .await
        .unwrap()
}

async fn hide_the_solution(pool: &PgPool) {
    run(
        pool,
        "UPDATE solutions SET hidden_at = now(), hidden_reason = 'spam', hidden_note = 'Vende'",
    )
    .await;
}

// The poster removes.

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_poster_removes_it_and_it_is_gone_from_its_page_and_every_problem_it_addressed(
    pool: PgPool,
) {
    let people = joses_solution_of_anas_problem(&pool).await;
    // One said by somebody else, which goes too.
    say(&pool, &people.ana, 1, 2).await;
    say(&pool, &people.jose, 1, 3).await;
    assert_eq!(
        problems_of(&pool, Some(&people.jose)).await,
        (vec![1, 2, 3], 3)
    );

    let response = remove(&pool, &people.jose).await;

    assert_sent_to(&response, REMOVED);
    for reader in [None, Some(&people.jose)] {
        let page = read(&pool, "/api/v1/solutions/1", reader).await;
        assert_eq!(page.status, StatusCode::NOT_FOUND);
        for problem in 1..=3 {
            assert_eq!(solutions_of(&pool, problem, reader).await, (vec![], 0));
        }
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_removal_leaves_a_record_with_no_content_and_takes_its_reports(pool: PgPool) {
    let people = joses_solution_of_anas_problem(&pool).await;
    run(
        &pool,
        "INSERT INTO reports (solution_id, reason, text, received_at)
         SELECT id, 'other', 'Dice «Mapa de la basura»', now() FROM solutions",
    )
    .await;

    remove(&pool, &people.jose).await;

    let records = records(&pool).await;
    assert_eq!(records.len(), 1);
    // Every column there is, so one that held the Repository would show.
    let mut record = records[0].as_object().unwrap().clone();
    for date in ["posted_at", "removed_at"] {
        assert!(record.remove(date).unwrap().is_string(), "{date}");
    }
    assert_eq!(
        Value::Object(record),
        json!({
            "kind": "solution",
            "number": 1,
            "posted_by": people.jose.member.id().as_uuid().to_string(),
            "removed_reason": null,
            "hidden_at": null,
            "hidden_reason": null,
        })
    );
    let reports: i64 = sqlx::query_scalar("SELECT count(*) FROM reports")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(reports, 0);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn its_repository_is_posted_again_right_after_and_takes_a_new_number(pool: PgPool) {
    let people = joses_solution_of_anas_problem(&pool).await;
    remove(&pool, &people.jose).await;

    let again = propose(&pool, &people.jose, 1, MAP).await;

    assert_sent_to(
        &again,
        "/problemas/1-falta-alumbrado-en-el-parque?aviso=solucion-publicada",
    );
    assert_eq!(solutions_of(&pool, 1, None).await, (vec![2], 1));
    let first = read(&pool, "/api/v1/solutions/1", None).await;
    assert_eq!(first.status, StatusCode::NOT_FOUND);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn another_solution_and_its_statements_stay(pool: PgPool) {
    let people = joses_solution_of_anas_problem(&pool).await;
    propose(&pool, &people.ana, 1, CUTS).await;

    remove(&pool, &people.jose).await;

    assert_eq!(solutions_of(&pool, 1, None).await, (vec![2], 1));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_hidden_solution_is_removed_and_its_record_keeps_the_hide_without_its_note(pool: PgPool) {
    let people = joses_solution_of_anas_problem(&pool).await;
    hide_the_solution(&pool).await;

    let response = remove(&pool, &people.jose).await;

    assert_sent_to(&response, REMOVED);
    let record = records(&pool).await.remove(0);
    assert_eq!(record["hidden_reason"], "spam");
    assert!(record["hidden_at"].is_string());
    assert!(!record.to_string().contains("Vende"));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_blocked_poster_and_one_on_an_older_consent_remove_theirs(pool: PgPool) {
    let people = joses_solution_of_anas_problem(&pool).await;
    let block = MemberToBlock::read("jose", "spam", None).unwrap();
    block_by_username(&pool, &common::block_list_key(), &block)
        .await
        .unwrap();
    run(
        &pool,
        "UPDATE members SET consent_version = consent_version - 1",
    )
    .await;

    let response = remove(&pool, &people.jose).await;

    assert_sent_to(&response, REMOVED);
    assert_eq!(solutions_of(&pool, 1, None).await, (vec![], 0));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn pressing_twice_is_the_same_success_and_leaves_one_record(pool: PgPool) {
    let people = joses_solution_of_anas_problem(&pool).await;

    remove(&pool, &people.jose).await;
    let again = remove(&pool, &people.jose).await;

    assert_sent_to(&again, REMOVED);
    assert_eq!(records(&pool).await.len(), 1);
}

// Who may not.

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn another_member_is_refused_even_one_who_said_what_it_addresses(pool: PgPool) {
    let people = joses_solution_of_anas_problem(&pool).await;
    say(&pool, &people.ana, 1, 2).await;

    let response = remove(&pool, &people.ana).await;

    assert_sent_to(&response, "/soluciones/1");
    assert_eq!(problems_of(&pool, None).await, (vec![1, 2], 2));
    assert_eq!(records(&pool).await, Vec::<Value>::new());
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn one_posted_by_nobody_and_a_number_none_has_are_no_solution(pool: PgPool) {
    let people = joses_solution_of_anas_problem(&pool).await;
    // The Problem with the same number does not stand in for a Solution.
    let none = press(
        &pool,
        &people.ana,
        "/api/v1/solutions/2/remove",
        String::new(),
    )
    .await;
    run(&pool, "UPDATE solutions SET posted_by = NULL").await;

    let nobodys = remove(&pool, &people.jose).await;

    assert_sent_to(&none, "/soluciones/2");
    assert_sent_to(&nobodys, "/soluciones/1");
    assert_eq!(problems_of(&pool, None).await, (vec![1], 1));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn logged_out_it_leads_to_the_login_and_from_another_origin_it_is_refused(pool: PgPool) {
    let people = joses_solution_of_anas_problem(&pool).await;
    let uri = "/api/v1/solutions/1/remove";
    let logged_out = from_the_site(Method::POST, uri)
        .header(header::CONTENT_TYPE, FORM)
        .body(Body::empty())
        .unwrap();
    let cross_site = Request::builder()
        .method(Method::POST)
        .uri(uri)
        .header("sec-fetch-site", "cross-site")
        .header(header::CONTENT_TYPE, FORM)
        .header(header::COOKIE, &people.jose.cookie)
        .body(Body::empty())
        .unwrap();

    let logged_out = Site::new(&pool).send_from(NODE_PEER, logged_out).await;
    let cross_site = Site::new(&pool).send_from(NODE_PEER, cross_site).await;

    assert_sent_to(&logged_out, "/entrar?destino=solucion-1");
    assert_eq!(cross_site.status, StatusCode::FORBIDDEN);
    assert_eq!(problems_of(&pool, None).await, (vec![1], 1));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_number_that_is_not_a_number_is_a_plain_404(pool: PgPool) {
    let people = joses_solution_of_anas_problem(&pool).await;

    for number in ["uno", "01", "-1", "1-mapa-de-la-basura"] {
        let uri = format!("/api/v1/solutions/{number}/remove");
        let response = press(&pool, &people.jose, &uri, String::new()).await;

        assert_eq!(response.status, StatusCode::NOT_FOUND, "{number}");
    }
}

// At the same time as something else.

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn of_two_presses_at_once_one_removes_it_and_both_are_told_so(pool: PgPool) {
    let people = joses_solution_of_anas_problem(&pool).await;
    let mut other = pool.begin().await.unwrap();
    sqlx::query("SELECT id FROM solutions FOR UPDATE")
        .execute(&mut *other)
        .await
        .unwrap();

    let (first, second, ()) = tokio::join!(
        remove(&pool, &people.jose),
        remove(&pool, &people.jose),
        async {
            until_a_statement_waits(&pool).await;
            other.commit().await.unwrap();
        }
    );

    assert_sent_to(&first, REMOVED);
    assert_sent_to(&second, REMOVED);
    assert_eq!(records(&pool).await.len(), 1);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn one_removed_while_a_member_says_what_it_addresses_is_not_available(pool: PgPool) {
    let people = joses_solution_of_anas_problem(&pool).await;
    let mut removal = pool.begin().await.unwrap();
    sqlx::query("DELETE FROM solutions")
        .execute(&mut *removal)
        .await
        .unwrap();

    let uri = "/api/v1/problems/2/solutions/1/address";
    let (said, ()) = tokio::join!(press(&pool, &people.ana, uri, String::new()), async {
        until_a_statement_waits(&pool).await;
        removal.commit().await.unwrap();
    });

    assert!(
        said.header(header::LOCATION)
            .contains("error=solucion-no-disponible"),
        "{}",
        said.header(header::LOCATION)
    );
    assert_eq!(solutions_of(&pool, 2, None).await, (vec![], 0));
}

// What the record is for.

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn one_posted_and_removed_still_counts_toward_the_daily_cap(pool: PgPool) {
    let people = joses_solution_of_anas_problem(&pool).await;
    remove(&pool, &people.jose).await;
    // The second of his first day, posted an hour ago and removed too.
    propose(&pool, &people.jose, 1, CUTS).await;
    run(
        &pool,
        "UPDATE solutions SET created_at = created_at - interval '1 hour'",
    )
    .await;
    press(
        &pool,
        &people.jose,
        "/api/v1/solutions/2/remove",
        String::new(),
    )
    .await;

    let third = propose(&pool, &people.jose, 1, MAP).await;

    let location = third.header(header::LOCATION);
    assert!(
        location.contains("error=limite-primer-dia&horas="),
        "{location}"
    );
    assert_eq!(solutions_of(&pool, 1, None).await, (vec![], 0));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_cleanup_forgets_the_poster_once_the_solution_was_posted_more_than_a_day_ago(
    pool: PgPool,
) {
    let people = joses_solution_of_anas_problem(&pool).await;
    propose(&pool, &people.ana, 1, CUTS).await;
    remove(&pool, &people.jose).await;
    press(
        &pool,
        &people.ana,
        "/api/v1/solutions/2/remove",
        String::new(),
    )
    .await;
    run(
        &pool,
        "UPDATE removed_posts SET posted_at = now() - CASE number
             WHEN 1 THEN interval '24 hours 1 minute' ELSE interval '23 hours 59 minutes' END",
    )
    .await;
    let mut expected = records(&pool).await;

    api::clean_up(&pool, &common::empty_store(), &common::block_list_key())
        .await
        .unwrap();

    expected[0]["posted_by"] = Value::Null;
    assert_eq!(records(&pool).await, expected);
    assert!(expected[1]["posted_by"].is_string());
    // Nothing says any more that it was his.
    assert_sent_to(&remove(&pool, &people.jose).await, "/soluciones/1");
}

// Across the two kinds.

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn removing_a_problem_takes_the_statements_about_it_and_leaves_its_solutions(pool: PgPool) {
    let people = joses_solution_of_anas_problem(&pool).await;
    propose(&pool, &people.ana, 2, CUTS).await;
    // The second Solution addresses the first Problem too.
    say(&pool, &people.jose, 2, 1).await;
    assert_eq!(solutions_of(&pool, 1, None).await, (vec![1, 2], 2));

    remove_the_problem(&pool, &people.ana).await;

    assert_eq!(problems_of(&pool, None).await, (vec![], 0));
    let second = read(&pool, "/api/v1/solutions/2", None).await;
    assert_eq!(second.body["problemCount"], 1);
    assert_eq!(second.body["problems"][0]["number"], 2);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn each_kind_leaves_the_others_count_while_hidden_for_its_poster_too(pool: PgPool) {
    let people = joses_solution_of_anas_problem(&pool).await;
    say(&pool, &people.ana, 1, 2).await;

    hide_the_first(&pool).await;

    for reader in [None, Some(&people.ana), Some(&people.jose)] {
        assert_eq!(problems_of(&pool, reader).await, (vec![2], 1));
    }
    // Their own page still shows to its poster, with its Solutions.
    assert_eq!(
        solutions_of(&pool, 1, Some(&people.ana)).await,
        (vec![1], 1)
    );

    hide_the_solution(&pool).await;

    for reader in [None, Some(&people.ana), Some(&people.jose)] {
        assert_eq!(solutions_of(&pool, 2, reader).await, (vec![], 0));
    }
    assert_eq!(problems_of(&pool, Some(&people.jose)).await, (vec![2], 1));
}
