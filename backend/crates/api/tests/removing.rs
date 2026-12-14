//! A **Member** removing a **Problem** they posted, on a freshly migrated Postgres per test:
//! the form route, where it sends the browser, that the reads no longer have the **Problem**,
//! and what the database keeps of it, which only the tables show: no row holding its text, and
//! the record of the removal. Then what the record is for: a **Removed** Problem still counts
//! toward the posting caps, and the hourly cleanup lets the record forget its poster. Time
//! moves by rewriting the timestamps; nothing sleeps. Last, a maintainer removing any Problem
//! through `backend problem remove`, called through the function the `api` crate re-exports.
//!
//! What a removal leaves in the logs is in `removal_logging.rs`, and what the command leaves in
//! `remove_command_logging.rs`.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use api::{
    MemberToBlock, MemoryStore, ProblemCommandError, ProblemToHide, ProblemToRemove, StoreAdapter,
    UnreadableProblemCommand, block_by_username, hide_problem_by_number, remove_problem_by_number,
};
use axum::body::Body;
use axum::http::{Method, Request, StatusCode, header};
use serde_json::{Value, json};
use sqlx::PgPool;

use common::{LoggedIn, NODE_PEER, Site, TestResponse, from_the_site, logged_in_member, send};

const FORM: &str = "application/x-www-form-urlencoded";

/// The title of the **Problem** each test removes, numbered 1.
const TITLE: &str = "Falta alumbrado en el parque";

/// Its description.
const DESCRIPTION: &str = "Desde marzo no hay luz.";

/// Its **Place**.
const PLACE: &str = "Parque de Chillogallo";

/// Where the browser is sent once the **Problem** is removed.
const REMOVED: &str = "/?aviso=problema-eliminado";

/// Stores the next **Problem**, titled [`TITLE`], posted by `poster` (nobody when `None`)
/// `age` ago (Postgres syntax, such as `1 hour`).
async fn problem_posted_by(pool: &PgPool, poster: Option<&LoggedIn>, age: &str) {
    sqlx::query(
        "INSERT INTO problems (title, description, place, posted_by, created_at, updated_at)
         VALUES ($1, $2, $3, $4, now() - $5::interval, now() - $5::interval)",
    )
    .bind(TITLE)
    .bind(DESCRIPTION)
    .bind(PLACE)
    .bind(poster.map(|poster| poster.member.id().as_uuid()))
    .bind(age)
    .execute(pool)
    .await
    .unwrap();
}

/// Ana, logged in, and the **Problem** numbered 1, posted by her an hour ago.
async fn ana_and_her_problem(pool: &PgPool) -> LoggedIn {
    let ana = logged_in_member(pool, "Ana").await;
    problem_posted_by(pool, Some(&ana), "1 hour").await;
    ana
}

/// A **Vote** by `voter` on the **Problem** numbered `number`.
async fn vote(pool: &PgPool, voter: &LoggedIn, number: i64) {
    sqlx::query(
        "INSERT INTO votes (problem_id, member_id, cast_at)
         SELECT id, $2, now() FROM problems WHERE number = $1",
    )
    .bind(number)
    .bind(voter.member.id().as_uuid())
    .execute(pool)
    .await
    .unwrap();
}

/// A **Report** about the **Problem** numbered `number`, quoting it.
async fn report(pool: &PgPool, number: i64) {
    sqlx::query(
        "INSERT INTO reports (problem_id, reason, text, received_at)
         SELECT id, 'personal-data', $2, now() FROM problems WHERE number = $1",
    )
    .bind(number)
    .bind(format!("Dice «{TITLE}» y da mi nombre"))
    .execute(pool)
    .await
    .unwrap();
}

/// What `backend problem hide --number 1 --reason personal-data --note <note>` runs.
async fn hide_the_first(pool: &PgPool, note: &str) {
    let problem = ProblemToHide::read("1", "personal-data", Some(note)).unwrap();
    hide_problem_by_number(pool, &problem).await.unwrap();
}

async fn block(pool: &PgPool, username: &str) {
    let block = MemberToBlock::read(username, "spam", None).unwrap();
    block_by_username(pool, &common::block_list_key(), &block)
        .await
        .unwrap();
}

fn remove_path(number: &str) -> String {
    format!("/api/v1/problems/{number}/remove")
}

/// A browser on the site pressing "Sí, eliminar" on the **Problem** at `number`, as
/// `cookie`'s Member, or as nobody.
fn pressing(number: &str, cookie: Option<&str>) -> Request<Body> {
    let mut request =
        from_the_site(Method::POST, &remove_path(number)).header(header::CONTENT_TYPE, FORM);
    if let Some(cookie) = cookie {
        request = request.header(header::COOKIE, cookie);
    }
    request.body(Body::empty()).unwrap()
}

/// `member` presses "Sí, eliminar" on the **Problem** numbered 1.
async fn remove(pool: &PgPool, member: &LoggedIn) -> TestResponse {
    remove_number(pool, member, "1").await
}

/// `member` presses "Sí, eliminar" on the **Problem** at `number`.
async fn remove_number(pool: &PgPool, member: &LoggedIn, number: &str) -> TestResponse {
    let request = pressing(number, Some(&member.cookie));
    Site::new(pool).send_from(NODE_PEER, request).await
}

/// `member` posts the form at `/publicar` with `body`.
async fn post(pool: &PgPool, member: &LoggedIn, body: &str) -> TestResponse {
    let request = from_the_site(Method::POST, "/api/v1/problems")
        .header(header::CONTENT_TYPE, FORM)
        .header(header::COOKIE, &member.cookie)
        .body(Body::from(body.to_owned()))
        .unwrap();
    Site::new(pool).send_from(NODE_PEER, request).await
}

fn assert_sent_to(response: &TestResponse, location: &str) {
    assert_eq!(response.status, StatusCode::SEE_OTHER);
    assert_eq!(response.header(header::LOCATION), location);
}

async fn count(pool: &PgPool, query: &'static str) -> i64 {
    sqlx::query_scalar(query).fetch_one(pool).await.unwrap()
}

/// How many **Problems**, **Votes**, **Reports** and records of removals are stored.
async fn stored(pool: &PgPool) -> [i64; 4] {
    [
        count(pool, "SELECT count(*) FROM problems").await,
        count(pool, "SELECT count(*) FROM votes").await,
        count(pool, "SELECT count(*) FROM reports").await,
        count(pool, "SELECT count(*) FROM removed_posts").await,
    ]
}

/// Every record of a removal, each as one JSON object of its columns, in order of number.
async fn records(pool: &PgPool) -> Vec<Value> {
    sqlx::query_scalar("SELECT to_jsonb(removed_posts) FROM removed_posts ORDER BY number")
        .fetch_all(pool)
        .await
        .unwrap()
}

/// Whether the record of the **Problem** numbered 1 says it was removed within the last
/// minute and posted `age` ago, give or take a minute.
async fn recorded_dates_are(pool: &PgPool, age: &str) -> bool {
    sqlx::query_scalar(
        "SELECT removed_at > now() - interval '1 minute'
                AND posted_at BETWEEN now() - $1::interval - interval '1 minute'
                                  AND now() - $1::interval + interval '1 minute'
         FROM removed_posts WHERE number = 1",
    )
    .bind(age)
    .fetch_one(pool)
    .await
    .unwrap()
}

fn id_of(member: &LoggedIn) -> String {
    member.member.id().as_uuid().to_string()
}

/// Asserts that no column of any record holds a word of the **Problem**.
fn assert_no_text(records: &[Value]) {
    let records = serde_json::to_string(records).unwrap();
    for text in [TITLE, DESCRIPTION, PLACE, "alumbrado", "Chillogallo"] {
        assert!(!records.contains(text), "{text:?} in {records}");
    }
}

// The poster removes.

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_poster_removes_their_problem_and_is_sent_to_the_list_with_the_notice(pool: PgPool) {
    let ana = ana_and_her_problem(&pool).await;

    let response = remove(&pool, &ana).await;

    assert_sent_to(&response, REMOVED);
    assert_eq!(stored(&pool).await, [0, 0, 0, 1]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_removed_problem_is_gone_from_its_read_both_orders_of_the_list_the_count_and_the_sitemap(
    pool: PgPool,
) {
    let ana = ana_and_her_problem(&pool).await;
    let jose = logged_in_member(&pool, "José").await;
    problem_posted_by(&pool, Some(&jose), "2 hours").await;
    vote(&pool, &jose, 1).await;

    remove(&pool, &ana).await;

    for reader in [None, Some(ana.cookie.as_str())] {
        let read = send(&pool, Method::GET, "/api/v1/problems/1", reader).await;
        assert_eq!(read.status, StatusCode::NOT_FOUND);
        for order in ["newest", "votes"] {
            let uri = format!("/api/v1/problems?order={order}");
            let list = send(&pool, Method::GET, &uri, reader).await;
            let numbers: Vec<&Value> = list.body["items"]
                .as_array()
                .unwrap()
                .iter()
                .map(|item| &item["number"])
                .collect();
            assert_eq!(numbers, [2], "{order}");
            assert_eq!(list.body["total"], 1, "{order}");
        }
    }
    let sitemap = send(&pool, Method::GET, "/api/v1/problems/sitemap", None).await;
    let numbers: Vec<&Value> = sitemap.body["problems"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| &entry["number"])
        .collect();
    assert_eq!(numbers, [2]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_removal_leaves_no_row_that_refers_to_the_problem_and_a_record_with_no_text(
    pool: PgPool,
) {
    let ana = ana_and_her_problem(&pool).await;
    let jose = logged_in_member(&pool, "José").await;
    problem_posted_by(&pool, Some(&jose), "2 hours").await;
    vote(&pool, &jose, 1).await;
    vote(&pool, &ana, 1).await;
    vote(&pool, &jose, 2).await;
    report(&pool, 1).await;
    report(&pool, 2).await;

    remove(&pool, &ana).await;

    let about_another = "SELECT count(*) FROM votes JOIN problems ON problems.id = problem_id
                         WHERE number <> 2";
    let reported_another = "SELECT count(*) FROM reports JOIN problems ON problems.id = problem_id
                            WHERE number <> 2";
    assert_eq!(
        count(&pool, "SELECT count(*) FROM problems WHERE number = 1").await,
        0
    );
    assert_eq!(count(&pool, about_another).await, 0);
    assert_eq!(count(&pool, reported_another).await, 0);
    assert_eq!(stored(&pool).await, [1, 1, 1, 1]);
    let records = records(&pool).await;
    let record = records[0].as_object().unwrap();
    assert_eq!(record["kind"], "problem");
    assert_eq!(record["number"], 1);
    assert_eq!(record["posted_by"], id_of(&ana).as_str());
    assert_eq!(record["removed_reason"], Value::Null);
    assert_eq!(record["hidden_at"], Value::Null);
    assert_eq!(record["hidden_reason"], Value::Null);
    assert!(recorded_dates_are(&pool, "1 hour").await, "{record:?}");
    assert_no_text(&records);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_removal_leaves_none_of_its_links_and_no_row_for_a_tag_it_alone_carried(pool: PgPool) {
    let ana = logged_in_member(&pool, "Ana").await;
    let jose = logged_in_member(&pool, "José").await;
    post(
        &pool,
        &ana,
        "title=Sin+luz&description=Nada.&category=seguridad&category=servicios-basicos\
         &tags=Chillogallo%2C+buses",
    )
    .await;
    post(
        &pool,
        &jose,
        "title=Sin+buses&description=Nada.&category=movilidad&tags=Buses",
    )
    .await;

    remove(&pool, &ana).await;

    let links_of_another = "SELECT count(*) FROM problem_categories
                            JOIN problems ON problems.id = problem_id WHERE number <> 2";
    let tags_of_another = "SELECT count(*) FROM problem_tags
                           JOIN problems ON problems.id = problem_id WHERE number <> 2";
    assert_eq!(
        count(&pool, "SELECT count(*) FROM problem_categories").await,
        1
    );
    assert_eq!(count(&pool, links_of_another).await, 0);
    assert_eq!(count(&pool, "SELECT count(*) FROM problem_tags").await, 1);
    assert_eq!(count(&pool, tags_of_another).await, 0);
    let tags: Vec<String> = sqlx::query_scalar("SELECT display FROM tags")
        .fetch_all(&pool)
        .await
        .unwrap();
    assert_eq!(tags, ["buses"]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_maintainers_removal_of_a_hidden_problem_deletes_the_tag_only_it_carried(pool: PgPool) {
    let ana = logged_in_member(&pool, "Ana").await;
    post(
        &pool,
        &ana,
        "title=Sin+luz&description=Nada.&category=seguridad&tags=Chillogallo",
    )
    .await;
    hide_the_first(&pool, "").await;

    let problem = ProblemToRemove::read("1", "personal-data").unwrap();
    remove_problem_by_number(
        &pool,
        &StoreAdapter::Memory(MemoryStore::default()),
        &problem,
    )
    .await
    .unwrap();

    assert_eq!(count(&pool, "SELECT count(*) FROM tags").await, 0);
    assert_eq!(count(&pool, "SELECT count(*) FROM problem_tags").await, 0);
    assert_eq!(
        count(&pool, "SELECT count(*) FROM problem_categories").await,
        0
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_problem_posted_more_than_a_day_before_its_removal_is_recorded_with_no_poster(
    pool: PgPool,
) {
    let ana = logged_in_member(&pool, "Ana").await;
    problem_posted_by(&pool, Some(&ana), "25 hours").await;

    let response = remove(&pool, &ana).await;

    assert_sent_to(&response, REMOVED);
    assert_eq!(records(&pool).await[0]["posted_by"], Value::Null);
    assert!(recorded_dates_are(&pool, "25 hours").await);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_second_press_is_answered_as_the_first_and_changes_nothing(pool: PgPool) {
    let ana = ana_and_her_problem(&pool).await;
    remove(&pool, &ana).await;
    let first = records(&pool).await;

    let again = remove(&pool, &ana).await;

    assert_sent_to(&again, REMOVED);
    assert_eq!(records(&pool).await, first);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_second_press_once_the_record_forgot_the_poster_is_sent_to_the_bare_address(
    pool: PgPool,
) {
    let ana = logged_in_member(&pool, "Ana").await;
    problem_posted_by(&pool, Some(&ana), "25 hours").await;
    remove(&pool, &ana).await;

    let again = remove(&pool, &ana).await;

    assert_sent_to(&again, "/problemas/1");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_blocked_member_removes_what_they_posted(pool: PgPool) {
    let ana = ana_and_her_problem(&pool).await;
    block(&pool, "ana").await;

    let response = remove(&pool, &ana).await;

    assert_sent_to(&response, REMOVED);
    assert_eq!(stored(&pool).await, [0, 0, 0, 1]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_member_on_an_older_privacy_notice_removes_without_accepting_it(pool: PgPool) {
    let ana = ana_and_her_problem(&pool).await;
    sqlx::query("UPDATE members SET consent_version = consent_version - 1")
        .execute(&pool)
        .await
        .unwrap();

    let response = remove(&pool, &ana).await;

    assert_sent_to(&response, REMOVED);
    assert_eq!(stored(&pool).await, [0, 0, 0, 1]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_poster_removes_a_hidden_problem_and_the_record_keeps_the_hide_but_not_its_note(
    pool: PgPool,
) {
    let ana = ana_and_her_problem(&pool).await;
    let note = "Nombra a una vecina";
    hide_the_first(&pool, note).await;

    let response = remove(&pool, &ana).await;

    assert_sent_to(&response, REMOVED);
    assert_eq!(stored(&pool).await, [0, 0, 0, 1]);
    let records = records(&pool).await;
    assert_eq!(records[0]["hidden_reason"], "personal-data");
    let hidden_recently: bool = sqlx::query_scalar(
        "SELECT hidden_at > now() - interval '1 minute' FROM removed_posts WHERE number = 1",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(hidden_recently, "{records:?}");
    let all = serde_json::to_string(&records).unwrap();
    assert!(!all.contains(note), "{all}");
    assert_no_text(&records);
}

// Nothing changes.

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn another_member_is_sent_to_the_bare_address_and_nothing_changes(pool: PgPool) {
    ana_and_her_problem(&pool).await;
    let jose = logged_in_member(&pool, "José").await;
    vote(&pool, &jose, 1).await;

    let response = remove(&pool, &jose).await;

    assert_sent_to(&response, "/problemas/1");
    assert_eq!(stored(&pool).await, [1, 1, 0, 0]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_problem_posted_by_nobody_is_no_problem_to_a_member(pool: PgPool) {
    problem_posted_by(&pool, None, "1 hour").await;
    let jose = logged_in_member(&pool, "José").await;

    let response = remove(&pool, &jose).await;

    assert_sent_to(&response, "/problemas/1");
    assert_eq!(stored(&pool).await, [1, 0, 0, 0]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn nobody_logged_in_is_sent_to_log_in_and_nothing_changes(pool: PgPool) {
    ana_and_her_problem(&pool).await;

    let response = Site::new(&pool)
        .send_from(NODE_PEER, pressing("1", None))
        .await;

    assert_sent_to(&response, "/entrar?destino=problema-1");
    assert_eq!(stored(&pool).await, [1, 0, 0, 0]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_removal_from_another_origin_is_refused_and_nothing_changes(pool: PgPool) {
    let ana = ana_and_her_problem(&pool).await;
    let request = Request::builder()
        .method(Method::POST)
        .uri(remove_path("1"))
        .header("sec-fetch-site", "cross-site")
        .header(header::CONTENT_TYPE, FORM)
        .header(header::COOKIE, &ana.cookie)
        .body(Body::empty())
        .unwrap();

    let response = Site::new(&pool).send_from(NODE_PEER, request).await;

    assert_eq!(response.status, StatusCode::FORBIDDEN);
    assert_eq!(stored(&pool).await, [1, 0, 0, 0]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_number_that_is_not_a_number_is_a_plain_404(pool: PgPool) {
    let ana = ana_and_her_problem(&pool).await;

    for number in ["uno", "01", "-1", "1-falta-alumbrado"] {
        let request = pressing(number, Some(&ana.cookie));
        let response = Site::new(&pool).send_from(NODE_PEER, request).await;

        assert_eq!(response.status, StatusCode::NOT_FOUND, "{number}");
    }
    assert_eq!(stored(&pool).await, [1, 0, 0, 0]);
}

// After a removal.

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_next_problem_posted_after_a_removal_takes_a_new_number(pool: PgPool) {
    let ana = ana_and_her_problem(&pool).await;
    remove(&pool, &ana).await;

    let response = post(
        &pool,
        &ana,
        "title=Baches+en+la+calle&description=Desde+enero.&category=salud",
    )
    .await;

    assert_sent_to(&response, "/problemas/2-baches-en-la-calle?aviso=publicado");
    let numbers: Vec<i64> = sqlx::query_scalar("SELECT number FROM problems")
        .fetch_all(&pool)
        .await
        .unwrap();
    assert_eq!(numbers, [2]);
}

// A Removed Problem still counts toward the posting caps (ADR 0019).

/// The body of a **Problem** of its own, titled `Problema <n>`.
fn problem_form(n: u32) -> String {
    format!("title=Problema+{n}&description=Lo+que+pasa+{n}.&category=salud")
}

/// Lets `interval` (Postgres syntax, such as `1 hour`) pass for every **Problem** stored and
/// every one removed, by moving when each was posted, and removed, that far into the past.
async fn let_posts_age(pool: &PgPool, interval: &str) {
    sqlx::query(
        "UPDATE problems
         SET created_at = created_at - $1::interval, updated_at = updated_at - $1::interval",
    )
    .bind(interval)
    .execute(pool)
    .await
    .unwrap();
    sqlx::query(
        "UPDATE removed_posts
         SET posted_at = posted_at - $1::interval, removed_at = removed_at - $1::interval",
    )
    .bind(interval)
    .execute(pool)
    .await
    .unwrap();
}

/// `member` posts the **Problem** numbered `n`, titled `Problema <n>`, and removes it.
async fn posts_and_removes(pool: &PgPool, member: &LoggedIn, n: u32) {
    let posted = post(pool, member, &problem_form(n)).await;
    assert_sent_to(
        &posted,
        &format!("/problemas/{n}-problema-{n}?aviso=publicado"),
    );
    let removed = remove_number(pool, member, &n.to_string()).await;
    assert_sent_to(&removed, REMOVED);
}

/// `member` posts and removes `count` **Problems**, each an hour before the next, the last
/// posted an hour ago.
async fn posted_and_removed_hourly(pool: &PgPool, member: &LoggedIn, count: u32) {
    for n in 1..=count {
        posts_and_removes(pool, member, n).await;
        let_posts_age(pool, "1 hour").await;
    }
}

/// Ends `member`'s first day, by moving when they consented two days into the past.
async fn end_first_day_of(pool: &PgPool, member: &LoggedIn) {
    sqlx::query("UPDATE members SET consented_at = consented_at - interval '2 days' WHERE id = $1")
        .bind(member.member.id().as_uuid())
        .execute(pool)
        .await
        .unwrap();
}

/// What the posting form reads before it is written: the refusal and the wait, if any.
async fn posting_state_of(pool: &PgPool, member: &LoggedIn) -> Value {
    let response = send(
        pool,
        Method::GET,
        "/api/v1/problems/posting",
        Some(&member.cookie),
    )
    .await;
    assert_eq!(response.status, StatusCode::OK);
    response.body
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_problem_posted_and_removed_within_the_minute_still_holds_the_minutes_cap(pool: PgPool) {
    let jose = logged_in_member(&pool, "José").await;
    posts_and_removes(&pool, &jose, 1).await;
    let_posts_age(&pool, "59 seconds").await;

    let state = posting_state_of(&pool, &jose).await;
    let second = post(&pool, &jose, &problem_form(2)).await;

    assert_eq!(
        state,
        json!({ "refusal": "perMinute", "wait": { "minutes": 1 } })
    );
    assert_sent_to(&second, "/publicar?error=limite-minuto&minutos=1");
    assert_eq!(stored(&pool).await, [0, 0, 0, 1]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn two_problems_posted_and_removed_on_the_first_day_still_hold_its_cap(pool: PgPool) {
    let jose = logged_in_member(&pool, "José").await;
    posted_and_removed_hourly(&pool, &jose, 2).await;

    let state = posting_state_of(&pool, &jose).await;
    let third = post(&pool, &jose, &problem_form(3)).await;

    // The first was posted 2 hours ago, so it leaves the day in 22.
    assert_eq!(
        state,
        json!({ "refusal": "firstDay", "wait": { "hours": 22 } })
    );
    assert_sent_to(&third, "/publicar?error=limite-primer-dia&horas=22");
    assert_eq!(stored(&pool).await, [0, 0, 0, 2]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn five_problems_posted_and_removed_in_a_day_still_hold_the_daily_cap(pool: PgPool) {
    let jose = logged_in_member(&pool, "José").await;
    end_first_day_of(&pool, &jose).await;
    posted_and_removed_hourly(&pool, &jose, 5).await;

    let state = posting_state_of(&pool, &jose).await;
    let sixth = post(&pool, &jose, &problem_form(6)).await;

    // The first was posted 5 hours ago, so it leaves the day in 19.
    assert_eq!(
        state,
        json!({ "refusal": "perDay", "wait": { "hours": 19 } })
    );
    assert_sent_to(&sixth, "/publicar?error=limite-diario&horas=19");
    assert_eq!(stored(&pool).await, [0, 0, 0, 5]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_removed_problem_still_counts_toward_the_sites_cap(pool: PgPool) {
    let ana = logged_in_member(&pool, "Ana").await;
    let jose = logged_in_member(&pool, "José").await;
    sqlx::query(
        "INSERT INTO problems (title, description, created_at, updated_at)
         SELECT 'Otro ' || n, 'Otro.', now() - interval '30 minutes',
                now() - interval '30 minutes'
         FROM generate_series(1, 59) AS n",
    )
    .execute(&pool)
    .await
    .unwrap();
    // The site's 60th Problem this hour, which Ana removes.
    posts_and_removes(&pool, &ana, 60).await;

    let state = posting_state_of(&pool, &jose).await;
    let response = post(&pool, &jose, &problem_form(61)).await;

    // The 59 others were posted 30 minutes ago, so the hour lets one more in 30 minutes.
    assert_eq!(
        state,
        json!({ "refusal": "siteWide", "wait": { "minutes": 30 } })
    );
    assert_sent_to(&response, "/publicar?error=limite-sitio&minutos=30");
    assert_eq!(stored(&pool).await, [59, 0, 0, 1]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_same_problem_is_posted_again_after_its_removal_and_counts_toward_the_caps(
    pool: PgPool,
) {
    let ana = ana_and_her_problem(&pool).await;
    remove(&pool, &ana).await;

    let again = post(
        &pool,
        &ana,
        "title=Falta+alumbrado+en+el+parque&description=Desde+marzo+no+hay+luz.&category=salud",
    )
    .await;

    assert_sent_to(
        &again,
        "/problemas/2-falta-alumbrado-en-el-parque?aviso=publicado",
    );
    // The Removed Problem and the new one are two on Ana's first day, the first posted an
    // hour ago.
    assert_eq!(
        posting_state_of(&pool, &ana).await,
        json!({ "refusal": "firstDay", "wait": { "hours": 23 } })
    );
}

// The hourly cleanup lets the records forget their posters (ADR 0022).

/// Moves when the **Problem** numbered `number` was posted, as its record says, to `age` ago.
async fn recorded_as_posted(pool: &PgPool, number: i64, age: &str) {
    sqlx::query("UPDATE removed_posts SET posted_at = now() - $2::interval WHERE number = $1")
        .bind(number)
        .bind(age)
        .execute(pool)
        .await
        .unwrap();
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_cleanup_forgets_the_poster_once_the_problem_was_posted_more_than_a_day_ago(
    pool: PgPool,
) {
    let ana = logged_in_member(&pool, "Ana").await;
    problem_posted_by(&pool, Some(&ana), "1 hour").await;
    problem_posted_by(&pool, Some(&ana), "1 hour").await;
    for number in ["1", "2"] {
        remove_number(&pool, &ana, number).await;
    }
    recorded_as_posted(&pool, 1, "24 hours 1 minute").await;
    recorded_as_posted(&pool, 2, "23 hours 59 minutes").await;
    let before = records(&pool).await;

    api::clean_up(&pool, &common::empty_store(), &common::block_list_key())
        .await
        .unwrap();

    let after = records(&pool).await;
    assert_eq!(after.len(), 2);
    assert_eq!(after[0]["posted_by"], Value::Null);
    assert_eq!(after[1]["posted_by"], id_of(&ana).as_str());
    let mut forgotten = before[0].clone();
    forgotten["posted_by"] = Value::Null;
    assert_eq!(after, [forgotten, before[1].clone()]);
}

// A maintainer removes any Problem with `backend problem remove` (spec #249).

/// What `backend problem remove --number <number> --reason <reason>` runs, answering how many
/// **Votes** and **Reports** went.
async fn maintainer_removes(
    pool: &PgPool,
    number: &str,
    reason: &str,
) -> Result<(u64, u64), ProblemCommandError> {
    let problem = ProblemToRemove::read(number, reason).unwrap();
    remove_problem_by_number(
        pool,
        &StoreAdapter::Memory(MemoryStore::default()),
        &problem,
    )
    .await
    .map(|removed| (removed.votes, removed.reports))
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_maintainer_removes_a_shown_problem_and_the_record_holds_the_reason(pool: PgPool) {
    let ana = ana_and_her_problem(&pool).await;
    let jose = logged_in_member(&pool, "José").await;
    vote(&pool, &jose, 1).await;
    vote(&pool, &ana, 1).await;
    report(&pool, 1).await;

    let removed = maintainer_removes(&pool, "1", "offensive-or-illegal").await;

    assert_eq!(removed, Ok((2, 1)));
    assert_eq!(stored(&pool).await, [0, 0, 0, 1]);
    let read = send(&pool, Method::GET, "/api/v1/problems/1", None).await;
    assert_eq!(read.status, StatusCode::NOT_FOUND);
    let records = records(&pool).await;
    assert_eq!(records[0]["kind"], "problem");
    assert_eq!(records[0]["number"], 1);
    assert_eq!(records[0]["removed_reason"], "offensive-or-illegal");
    assert_eq!(records[0]["posted_by"], id_of(&ana).as_str());
    assert_eq!(records[0]["hidden_at"], Value::Null);
    assert_eq!(records[0]["hidden_reason"], Value::Null);
    assert!(recorded_dates_are(&pool, "1 hour").await, "{records:?}");
    assert_no_text(&records);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_maintainer_removes_a_hidden_problem_and_the_record_keeps_the_hide_and_the_reason(
    pool: PgPool,
) {
    ana_and_her_problem(&pool).await;
    let note = "Nombra a una vecina";
    hide_the_first(&pool, note).await;

    let removed = maintainer_removes(&pool, "1", "spam").await;

    assert_eq!(removed, Ok((0, 0)));
    assert_eq!(stored(&pool).await, [0, 0, 0, 1]);
    let records = records(&pool).await;
    assert_eq!(records[0]["removed_reason"], "spam");
    assert_eq!(records[0]["hidden_reason"], "personal-data");
    assert_ne!(records[0]["hidden_at"], Value::Null);
    let all = serde_json::to_string(&records).unwrap();
    assert!(!all.contains(note), "{all}");
    assert_no_text(&records);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_maintainer_removes_a_problem_posted_by_nobody(pool: PgPool) {
    problem_posted_by(&pool, None, "3 days").await;

    let removed = maintainer_removes(&pool, "1", "personal-data").await;

    assert_eq!(removed, Ok((0, 0)));
    assert_eq!(stored(&pool).await, [0, 0, 0, 1]);
    let records = records(&pool).await;
    assert_eq!(records[0]["posted_by"], Value::Null);
    assert_eq!(records[0]["removed_reason"], "personal-data");
    assert!(recorded_dates_are(&pool, "3 days").await, "{records:?}");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_problem_a_maintainer_removed_still_counts_toward_its_posters_caps(pool: PgPool) {
    let jose = logged_in_member(&pool, "José").await;
    let posted = post(&pool, &jose, &problem_form(1)).await;
    assert_sent_to(&posted, "/problemas/1-problema-1?aviso=publicado");
    maintainer_removes(&pool, "1", "spam").await.unwrap();
    let_posts_age(&pool, "59 seconds").await;

    let state = posting_state_of(&pool, &jose).await;
    let second = post(&pool, &jose, &problem_form(2)).await;

    assert_eq!(
        state,
        json!({ "refusal": "perMinute", "wait": { "minutes": 1 } })
    );
    assert_sent_to(&second, "/publicar?error=limite-minuto&minutos=1");
    assert_eq!(stored(&pool).await, [0, 0, 0, 1]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_maintainer_removing_a_number_no_problem_has_changes_nothing_and_says_so(pool: PgPool) {
    let ana = ana_and_her_problem(&pool).await;
    vote(&pool, &ana, 1).await;

    let removed = maintainer_removes(&pool, "2", "spam").await;

    assert_eq!(removed, Err(ProblemCommandError::NoProblem(2)));
    assert_eq!(stored(&pool).await, [1, 1, 0, 0]);
    assert_eq!(
        ProblemCommandError::NoProblem(2).to_string(),
        "no Problem has the number 2; nothing changed"
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_maintainer_removing_a_removed_problem_changes_nothing_and_says_so(pool: PgPool) {
    let ana = logged_in_member(&pool, "Ana").await;
    problem_posted_by(&pool, Some(&ana), "1 hour").await;
    problem_posted_by(&pool, Some(&ana), "1 hour").await;
    remove(&pool, &ana).await;
    maintainer_removes(&pool, "2", "spam").await.unwrap();
    let before = records(&pool).await;

    // The first removed by Ana, the second by a maintainer.
    for (given, number) in [("1", 1), ("2", 2)] {
        let again = maintainer_removes(&pool, given, "other").await;

        assert_eq!(again, Err(ProblemCommandError::AlreadyRemoved(number)));
    }
    assert_eq!(records(&pool).await, before);
    assert_eq!(stored(&pool).await, [0, 0, 0, 2]);
    assert_eq!(
        ProblemCommandError::AlreadyRemoved(2).to_string(),
        "Problem 2 is already Removed; nothing changed"
    );
}

#[test]
fn removing_for_a_reason_that_is_not_one_of_the_four_is_refused() {
    for reason in ["", "abuse", "Spam", "personal_data", " spam"] {
        let read = ProblemToRemove::read("1", reason);

        assert_eq!(
            read,
            Err(UnreadableProblemCommand::UnknownReasonToRemove(
                reason.to_owned()
            )),
            "{reason:?}"
        );
    }
    assert_eq!(
        UnreadableProblemCommand::UnknownReasonToRemove("abuse".to_owned()).to_string(),
        "`abuse` is not a reason to remove a Problem; give one of personal-data, spam, \
         offensive-or-illegal or other"
    );
}

#[test]
fn removing_a_number_written_as_no_address_writes_it_is_refused() {
    for number in ["", "uno", "01", "-1", "1-falta-alumbrado"] {
        assert_eq!(
            ProblemToRemove::read(number, "spam"),
            Err(UnreadableProblemCommand::NotANumber(number.to_owned())),
            "{number:?}"
        );
    }
}
