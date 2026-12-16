//! **Leaving the site** (ADR 0017), on a freshly migrated Postgres per test: the button of the
//! confirmation page, the Operator's command, which must erase the same, how the cleanup
//! lets the records of departures age, and how the leaves are applied again after a database
//! backup is restored.
//!
//! The erasure is itself the rule here, so these tests read the tables directly. Time moves
//! by rewriting `departed_at`; nothing sleeps. A backup is every row of the tables of Member
//! login, and restoring it replaces them all, as restoring a dump does.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use axum::body::Body;
use axum::http::{Method, StatusCode, header};
use sqlx::PgPool;
use uuid::Uuid;

use common::{
    LoggedIn, NODE_PEER, Site, TestResponse, from_the_site, log_in, logged_in_member,
    pending_login, post_problem_as, send,
};

const LEAVE: &str = "/api/v1/me/leave";
const SEND_CODE: &str = "/api/v1/login/codes";
const BECOME_MEMBER: &str = "/api/v1/members";
const ME: &str = "/api/v1/me";

const FORM: &str = "application/x-www-form-urlencoded";

/// How many rows each table of Member login holds: `members`, `logins`, `sessions`,
/// `login_attempts` and `sent_login_codes`, which can name a **Member** or their address,
/// then `retired_usernames` and `departures`, which outlive them.
async fn rows(pool: &PgPool) -> [i64; 7] {
    let counts: (i64, i64, i64, i64, i64, i64, i64) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM members),
                (SELECT count(*) FROM logins),
                (SELECT count(*) FROM sessions),
                (SELECT count(*) FROM login_attempts),
                (SELECT count(*) FROM sent_login_codes),
                (SELECT count(*) FROM retired_usernames),
                (SELECT count(*) FROM departures)",
    )
    .fetch_one(pool)
    .await
    .unwrap();
    <[i64; 7]>::from(counts)
}

async fn count(pool: &PgPool, sql: &'static str) -> i64 {
    sqlx::query_scalar(sql).fetch_one(pool).await.unwrap()
}

/// The cookies `response` set, each as `name=value; attributes`.
fn set_cookies(response: &TestResponse) -> Vec<&str> {
    let values = response.headers.get_all(header::SET_COOKIE);
    values.iter().map(|value| value.to_str().unwrap()).collect()
}

/// A browser on the site posts a form with `body` to `uri`, with `cookie` as its cookies.
async fn post_form(pool: &PgPool, uri: &str, cookie: Option<&str>, body: &str) -> TestResponse {
    let mut request = from_the_site(Method::POST, uri).header(header::CONTENT_TYPE, FORM);
    if let Some(cookie) = cookie {
        request = request.header(header::COOKIE, cookie);
    }
    let request = request.body(Body::from(body.to_owned())).unwrap();
    Site::new(pool).send_from(NODE_PEER, request).await
}

/// The **Member** `username`, logged in on two devices, who also asked for a **Login code**
/// from a third browser and proved their address in a fourth: every kind of row that names
/// them or their address exists. Answers the Member as the first device knows them.
async fn member_with_a_row_in_every_table(pool: &PgPool, username: &str) -> LoggedIn {
    let member = logged_in_member(pool, username).await;
    log_in(pool, &member.member).await;
    let asked = post_form(pool, SEND_CODE, None, &format!("email={}", member.email)).await;
    assert_eq!(asked.header(header::LOCATION), "/entrar/codigo");
    pending_login(pool, &member.email).await;
    member
}

/// "Sí, dejar el sitio", pressed in the browser whose cookies are `cookie`.
async fn leave(pool: &PgPool, cookie: &str) -> TestResponse {
    send(pool, Method::POST, LEAVE, Some(cookie)).await
}

/// Whoever holds the **Pending login** `cookie` asks to be the **Member** `username`, with
/// both boxes ticked.
async fn pick(pool: &PgPool, cookie: &str, username: &str) -> TestResponse {
    let body = format!("username={username}&is_15_or_older=on&accepts_privacy_notice=on");
    post_form(pool, BECOME_MEMBER, Some(cookie), &body).await
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn leaving_removes_every_row_that_names_the_member_or_their_address(pool: PgPool) {
    let jose = member_with_a_row_in_every_table(&pool, "José").await;
    // members, logins, sessions, login_attempts, sent_login_codes, retired, departures
    assert_eq!(rows(&pool).await, [1, 1, 2, 2, 2, 0, 0]);

    leave(&pool, &jose.cookie).await;

    assert_eq!(rows(&pool).await, [0, 0, 0, 0, 0, 1, 1]);
}

/// A **Problem** **posted by** the **Member** `member`, which nothing can post through the
/// site yet. Answers its id.
async fn a_problem_posted_by(pool: &PgPool, member: &LoggedIn) -> Uuid {
    sqlx::query_scalar(
        "INSERT INTO problems (title, description, posted_by, place)
         VALUES ('Sin agua', 'El barrio no tiene agua los fines de semana.', $1, 'Chillogallo')
         RETURNING id",
    )
    .bind(member.member.id().as_uuid())
    .fetch_one(pool)
    .await
    .unwrap()
}

/// Who posted each **Problem**, by id.
async fn posters(pool: &PgPool) -> Vec<(Uuid, Option<Uuid>)> {
    sqlx::query_as("SELECT id, posted_by FROM problems ORDER BY id")
        .fetch_all(pool)
        .await
        .unwrap()
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_problems_a_member_posted_remain_posted_by_nobody_once_they_leave(pool: PgPool) {
    let jose = logged_in_member(&pool, "José").await;
    let bea = logged_in_member(&pool, "bea").await;
    let first = a_problem_posted_by(&pool, &jose).await;
    let second = a_problem_posted_by(&pool, &jose).await;
    let beas = a_problem_posted_by(&pool, &bea).await;

    leave(&pool, &jose.cookie).await;

    let mut expected = vec![
        (first, None),
        (second, None),
        (beas, Some(bea.member.id().as_uuid())),
    ];
    expected.sort();
    assert_eq!(posters(&pool).await, expected);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_release_that_predates_posting_can_still_erase_a_member_who_posted(pool: PgPool) {
    // After a rollback, the older release's leave erases a Member without knowing `posted_by`
    // (ADR 0007): these are its writes on the rows a Member who posted has.
    let jose = logged_in_member(&pool, "José").await;
    let problem = a_problem_posted_by(&pool, &jose).await;
    let id = jose.member.id().as_uuid();

    let mut transaction = pool.begin().await.unwrap();
    for older_write in [
        "DELETE FROM sessions WHERE member_id = $1",
        "DELETE FROM logins WHERE member_id = $1",
        "DELETE FROM members WHERE id = $1",
    ] {
        sqlx::query(older_write)
            .bind(id)
            .execute(&mut *transaction)
            .await
            .unwrap();
    }
    transaction.commit().await.unwrap();

    assert_eq!(posters(&pool).await, [(problem, None)]);
}

/// A **Vote** by the **Member** `member` on the **Problem** `problem`, which nothing can cast
/// through the site yet.
async fn a_vote(pool: &PgPool, member: &LoggedIn, problem: Uuid) {
    sqlx::query("INSERT INTO votes (problem_id, member_id, cast_at) VALUES ($1, $2, now())")
        .bind(problem)
        .bind(member.member.id().as_uuid())
        .execute(pool)
        .await
        .unwrap();
}

/// Who holds each **Vote**, as (**Problem**, **Member**).
async fn votes(pool: &PgPool) -> Vec<(Uuid, Uuid)> {
    sqlx::query_as("SELECT problem_id, member_id FROM votes ORDER BY problem_id, member_id")
        .fetch_all(pool)
        .await
        .unwrap()
}

/// Two **Problems**, each with a **Vote** by `jose` and one by `bea`. Answers the Problems.
async fn votes_by_both(pool: &PgPool, jose: &LoggedIn, bea: &LoggedIn) -> [Uuid; 2] {
    let first = a_problem_posted_by(pool, bea).await;
    let second = a_problem_posted_by(pool, jose).await;
    for problem in [first, second] {
        a_vote(pool, jose, problem).await;
        a_vote(pool, bea, problem).await;
    }
    [first, second]
}

/// The **Votes** of `bea` alone on `problems`, as [`votes`] reads them.
fn beas_votes(bea: &LoggedIn, problems: [Uuid; 2]) -> Vec<(Uuid, Uuid)> {
    let mut expected: Vec<_> = problems
        .into_iter()
        .map(|problem| (problem, bea.member.id().as_uuid()))
        .collect();
    expected.sort();
    expected
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_member_who_voted_leaves_and_no_vote_names_them(pool: PgPool) {
    let jose = logged_in_member(&pool, "José").await;
    let bea = logged_in_member(&pool, "bea").await;
    let problems = votes_by_both(&pool, &jose, &bea).await;

    leave(&pool, &jose.cookie).await;

    assert_eq!(votes(&pool).await, beas_votes(&bea, problems));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_release_that_predates_votes_can_still_erase_a_member_who_voted(pool: PgPool) {
    // After a rollback, the older release's leave deletes the `members` row without knowing
    // `votes` (ADR 0007); the reference takes the Votes with it.
    let jose = logged_in_member(&pool, "José").await;
    let bea = logged_in_member(&pool, "bea").await;
    let problems = votes_by_both(&pool, &jose, &bea).await;
    let id = jose.member.id().as_uuid();

    let mut transaction = pool.begin().await.unwrap();
    for older_write in [
        "DELETE FROM sessions WHERE member_id = $1",
        "DELETE FROM logins WHERE member_id = $1",
        "UPDATE problems SET posted_by = NULL WHERE posted_by = $1",
        "DELETE FROM members WHERE id = $1",
    ] {
        sqlx::query(older_write)
            .bind(id)
            .execute(&mut *transaction)
            .await
            .unwrap();
    }
    transaction.commit().await.unwrap();

    assert_eq!(votes(&pool).await, beas_votes(&bea, problems));
}

/// `member` removes the **Problem** numbered `number`, which they posted.
async fn removes(pool: &PgPool, member: &LoggedIn, number: i64) {
    let uri = format!("/api/v1/problems/{number}/remove");
    let response = post_form(pool, &uri, Some(&member.cookie), "").await;
    assert_eq!(
        response.header(header::LOCATION),
        "/?aviso=problema-eliminado"
    );
}

/// Who posted each **Removed** **Problem**, as its record says, by number.
async fn removal_posters(pool: &PgPool) -> Vec<(i64, Option<Uuid>)> {
    sqlx::query_as("SELECT number, posted_by FROM removed_posts ORDER BY number")
        .fetch_all(pool)
        .await
        .unwrap()
}

/// José and Bea, each with a **Problem** they posted and removed: José's numbered 1, Bea's 2.
async fn removals_by_both(pool: &PgPool) -> (LoggedIn, LoggedIn) {
    let jose = logged_in_member(pool, "José").await;
    let bea = logged_in_member(pool, "bea").await;
    a_problem_posted_by(pool, &jose).await;
    a_problem_posted_by(pool, &bea).await;
    removes(pool, &jose, 1).await;
    removes(pool, &bea, 2).await;
    (jose, bea)
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_member_with_a_removal_record_leaves_and_no_record_names_them(pool: PgPool) {
    let (jose, bea) = removals_by_both(&pool).await;

    leave(&pool, &jose.cookie).await;

    let bea_id = bea.member.id().as_uuid();
    assert_eq!(removal_posters(&pool).await, [(1, None), (2, Some(bea_id))]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_release_that_predates_removing_can_still_erase_a_member_who_removed(pool: PgPool) {
    // After a rollback, the older release's leave deletes the Member's row without knowing
    // `removed_posts` (ADR 0007); the reference clears the record's poster by itself.
    let (jose, _) = removals_by_both(&pool).await;

    let mut transaction = pool.begin().await.unwrap();
    for older_write in [
        "DELETE FROM sessions WHERE member_id = $1",
        "DELETE FROM logins WHERE member_id = $1",
        "DELETE FROM members WHERE id = $1",
    ] {
        sqlx::query(older_write)
            .bind(jose.member.id().as_uuid())
            .execute(&mut *transaction)
            .await
            .unwrap();
    }
    transaction.commit().await.unwrap();

    assert_eq!(removal_posters(&pool).await[0], (1, None));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_problem_reads_as_posted_by_nobody_once_its_member_leaves(pool: PgPool) {
    let jose = logged_in_member(&pool, "José").await;
    a_problem_posted_by(&pool, &jose).await;
    let before = send(&pool, Method::GET, "/api/v1/problems/1", None).await;
    assert_eq!(before.body["postedBy"]["username"], "José");

    leave(&pool, &jose.cookie).await;

    let read = send(&pool, Method::GET, "/api/v1/problems/1", None).await;
    let listed = send(&pool, Method::GET, "/api/v1/problems", None).await;
    assert_eq!(read.status, StatusCode::OK);
    assert_eq!(read.body["postedBy"], serde_json::Value::Null);
    assert_eq!(read.body["place"], "Chillogallo");
    assert_eq!(listed.body["items"][0]["postedBy"], serde_json::Value::Null);
    assert_eq!(listed.body["items"][0]["place"], "Chillogallo");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_problem_keeps_its_categories_and_tags_once_its_member_leaves(pool: PgPool) {
    let jose = logged_in_member(&pool, "José").await;
    post_problem_as(
        &pool,
        &jose,
        "title=Sin+agua&description=Nada.&category=servicios-basicos&tags=Chillogallo",
    )
    .await;

    leave(&pool, &jose.cookie).await;

    let read = send(&pool, Method::GET, "/api/v1/problems/1", None).await;
    let listed = send(&pool, Method::GET, "/api/v1/problems", None).await;
    assert_eq!(read.body["postedBy"], serde_json::Value::Null);
    let filed = serde_json::json!([
        { "slug": "servicios-basicos", "name": "Agua y servicios básicos" }
    ]);
    assert_eq!(read.body["categories"], filed);
    assert_eq!(read.body["tags"], serde_json::json!(["chillogallo"]));
    assert_eq!(listed.body["items"][0]["categories"], filed);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_member_who_created_tags_leaves_and_the_log_holds_no_row_of_theirs(pool: PgPool) {
    let jose = logged_in_member(&pool, "José").await;
    let ana = logged_in_member(&pool, "Ana").await;
    post_problem_as(
        &pool,
        &jose,
        "title=Sin+agua&description=Nada.&category=servicios-basicos&tags=Chillogallo%2C+agua",
    )
    .await;
    post_problem_as(
        &pool,
        &ana,
        "title=Sin+luz&description=Nada.&category=servicios-basicos&tags=luz",
    )
    .await;

    leave(&pool, &jose.cookie).await;

    let members: Vec<Uuid> = sqlx::query_scalar("SELECT member_id FROM tag_creations")
        .fetch_all(&pool)
        .await
        .unwrap();
    assert_eq!(members, [ana.member.id().as_uuid()]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn leaving_retires_the_folded_username_and_records_the_departure(pool: PgPool) {
    let jose = logged_in_member(&pool, "José").await;

    leave(&pool, &jose.cookie).await;

    let retired: Vec<String> = sqlx::query_scalar("SELECT username_folded FROM retired_usernames")
        .fetch_all(&pool)
        .await
        .unwrap();
    assert_eq!(retired, ["jose"]);
    let departures: Vec<(Option<Uuid>, bool)> = sqlx::query_as(
        "SELECT member_id, departed_at > now() - interval '1 minute' FROM departures",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(departures, [(Some(jose.member.id().as_uuid()), true)]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn leaving_ends_the_session_on_every_device(pool: PgPool) {
    let jose = logged_in_member(&pool, "José").await;
    let phone = log_in(&pool, &jose.member).await;

    leave(&pool, &jose.cookie).await;

    let here = send(&pool, Method::GET, ME, Some(&jose.cookie)).await;
    let on_the_phone = send(&pool, Method::GET, ME, Some(&phone)).await;
    assert_eq!(here.status, StatusCode::UNAUTHORIZED);
    assert_eq!(on_the_phone.status, StatusCode::UNAUTHORIZED);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_member_who_left_lands_on_the_home_page_with_both_cookies_cleared(pool: PgPool) {
    let jose = logged_in_member(&pool, "José").await;

    let response = leave(&pool, &jose.cookie).await;

    assert_eq!(response.status, StatusCode::SEE_OTHER);
    assert_eq!(response.header(header::LOCATION), "/?aviso=despedida");
    assert_eq!(
        set_cookies(&response),
        [
            "__Host-session=; HttpOnly; Secure; Path=/; SameSite=Lax; Max-Age=0",
            "__Host-login=; HttpOnly; Secure; Path=/; SameSite=Lax; Max-Age=0",
        ]
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn leaving_touches_nothing_of_another_member(pool: PgPool) {
    let jose = member_with_a_row_in_every_table(&pool, "José").await;
    let bea = member_with_a_row_in_every_table(&pool, "bea").await;

    leave(&pool, &jose.cookie).await;

    assert_eq!(rows(&pool).await, [1, 1, 2, 2, 2, 1, 1]);
    let me = send(&pool, Method::GET, ME, Some(&bea.cookie)).await;
    assert_eq!(me.body["username"], "bea");
    assert_eq!(me.body["email"], "bea@example.test");
    let foreign_rows = count(
        &pool,
        "SELECT (SELECT count(*) FROM login_attempts WHERE address <> 'bea@example.test')
              + (SELECT count(*) FROM sent_login_codes WHERE address <> 'bea@example.test')",
    )
    .await;
    assert_eq!(foreign_rows, 0);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_address_of_a_member_who_left_can_become_a_new_member(pool: PgPool) {
    let jose = logged_in_member(&pool, "José").await;
    leave(&pool, &jose.cookie).await;
    let back = pending_login(&pool, &jose.email).await;

    let response = pick(&pool, &back, "pepe").await;

    assert_eq!(response.header(header::LOCATION), "/?aviso=bienvenida");
    let (new_id, email): (Uuid, String) = sqlx::query_as(
        "SELECT m.id, l.subject FROM members AS m JOIN logins AS l ON l.member_id = m.id
         WHERE m.username = 'pepe'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(email, jose.email);
    assert_ne!(new_id, jose.member.id().as_uuid());
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_person_who_comes_back_cannot_pick_their_old_username(pool: PgPool) {
    let jose = logged_in_member(&pool, "José").await;
    leave(&pool, &jose.cookie).await;
    let back = pending_login(&pool, &jose.email).await;

    let as_typed = pick(&pool, &back, "Jos%C3%A9").await;
    let folded_alike = pick(&pool, &back, "JOSE").await;

    assert_eq!(
        as_typed.header(header::LOCATION),
        "/entrar/nombre?error=ocupado&nombre=Jos%C3%A9"
    );
    assert_eq!(
        folded_alike.header(header::LOCATION),
        "/entrar/nombre?error=ocupado&nombre=JOSE"
    );
    assert_eq!(count(&pool, "SELECT count(*) FROM members").await, 0);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn nobody_else_can_take_the_username_of_a_member_who_left(pool: PgPool) {
    let jose = logged_in_member(&pool, "José").await;
    leave(&pool, &jose.cookie).await;
    let carla = pending_login(&pool, "carla@example.test").await;

    let response = pick(&pool, &carla, "jose").await;

    assert_eq!(
        response.header(header::LOCATION),
        "/entrar/nombre?error=ocupado&nombre=jose"
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn leaving_while_logged_out_changes_nothing_and_goes_to_the_login_page(pool: PgPool) {
    member_with_a_row_in_every_table(&pool, "José").await;
    let before = rows(&pool).await;

    let no_cookie = send(&pool, Method::POST, LEAVE, None).await;
    let stale = format!("__Host-session={}", "0".repeat(64));
    let stale_cookie = send(&pool, Method::POST, LEAVE, Some(&stale)).await;

    for response in [no_cookie, stale_cookie] {
        assert_eq!(response.status, StatusCode::SEE_OTHER);
        assert_eq!(response.header(header::LOCATION), "/entrar");
        assert!(set_cookies(&response).is_empty());
    }
    assert_eq!(rows(&pool).await, before);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn leaving_from_another_site_is_refused_and_changes_nothing(pool: PgPool) {
    let jose = logged_in_member(&pool, "José").await;
    let request = axum::http::Request::builder()
        .method(Method::POST)
        .uri(LEAVE)
        .header("sec-fetch-site", "cross-site")
        .header(header::COOKIE, &jose.cookie)
        .body(Body::empty())
        .unwrap();

    let response = Site::new(&pool).send_from(NODE_PEER, request).await;

    assert_eq!(response.status, StatusCode::FORBIDDEN);
    assert_eq!(count(&pool, "SELECT count(*) FROM members").await, 1);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn leaving_refuses_get(pool: PgPool) {
    let jose = logged_in_member(&pool, "José").await;

    let response = send(&pool, Method::GET, LEAVE, Some(&jose.cookie)).await;

    assert_eq!(response.status, StatusCode::METHOD_NOT_ALLOWED);
    assert_eq!(count(&pool, "SELECT count(*) FROM members").await, 1);
}

/// What the database still holds of `member`: the rows that name their id, the rows that
/// name their address, whether their folded **Username** is retired, and the departures
/// recorded with their id.
async fn kept_of(pool: &PgPool, member: &LoggedIn) -> (i64, i64, bool, i64) {
    sqlx::query_as(
        "SELECT (SELECT count(*) FROM members WHERE id = $1)
              + (SELECT count(*) FROM logins WHERE member_id = $1)
              + (SELECT count(*) FROM sessions WHERE member_id = $1),
                (SELECT count(*) FROM logins WHERE subject = $2)
              + (SELECT count(*) FROM login_attempts WHERE address = $2)
              + (SELECT count(*) FROM sent_login_codes WHERE address = $2),
                EXISTS (SELECT FROM retired_usernames WHERE username_folded = $3),
                (SELECT count(*) FROM departures WHERE member_id = $1)",
    )
    .bind(member.member.id().as_uuid())
    .bind(&member.email)
    .bind(member.member.username().folded())
    .fetch_one(pool)
    .await
    .unwrap()
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_operators_command_leaves_the_database_as_the_button_does(pool: PgPool) {
    let jose = member_with_a_row_in_every_table(&pool, "José").await;
    let pena = member_with_a_row_in_every_table(&pool, "Peña").await;
    member_with_a_row_in_every_table(&pool, "bea").await;
    assert_eq!(kept_of(&pool, &pena).await, (4, 5, false, 0));
    assert_eq!(kept_of(&pool, &pena).await, kept_of(&pool, &jose).await);

    leave(&pool, &jose.cookie).await;
    let left = api::leave_by_username(
        &pool,
        &common::empty_store(),
        &common::block_list_key(),
        "Peña",
    )
    .await
    .unwrap();

    assert_eq!(left, Some(pena.member.id()));
    assert_eq!(kept_of(&pool, &pena).await, (0, 0, true, 1));
    assert_eq!(kept_of(&pool, &pena).await, kept_of(&pool, &jose).await);
    // Only bea's rows are left, with the two retired Usernames and the two departures.
    assert_eq!(rows(&pool).await, [1, 1, 2, 2, 2, 2, 2]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_operators_command_finds_the_member_whatever_the_capitals_and_accents(pool: PgPool) {
    let pena = logged_in_member(&pool, "Peña").await;

    let left = api::leave_by_username(
        &pool,
        &common::empty_store(),
        &common::block_list_key(),
        "PENA",
    )
    .await
    .unwrap();

    assert_eq!(left, Some(pena.member.id()));
    assert_eq!(count(&pool, "SELECT count(*) FROM members").await, 0);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_operators_command_for_a_username_nobody_has_changes_nothing(pool: PgPool) {
    member_with_a_row_in_every_table(&pool, "José").await;
    let before = rows(&pool).await;

    let left = api::leave_by_username(
        &pool,
        &common::empty_store(),
        &common::block_list_key(),
        "josefa",
    )
    .await
    .unwrap();

    assert_eq!(left, None);
    assert_eq!(rows(&pool).await, before);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_operators_command_run_twice_records_one_departure(pool: PgPool) {
    logged_in_member(&pool, "José").await;

    api::leave_by_username(
        &pool,
        &common::empty_store(),
        &common::block_list_key(),
        "José",
    )
    .await
    .unwrap();
    let again = api::leave_by_username(
        &pool,
        &common::empty_store(),
        &common::block_list_key(),
        "José",
    )
    .await
    .unwrap();

    assert_eq!(again, None);
    assert_eq!(count(&pool, "SELECT count(*) FROM departures").await, 1);
}

/// Records that a **Member** left `ago` (Postgres syntax, such as `8 days`) before now, and
/// answers the id they had.
async fn departed(pool: &PgPool, ago: &str) -> Uuid {
    let member_id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO departures (member_id, departed_at) VALUES ($1, now() - $2::interval)",
    )
    .bind(member_id)
    .bind(ago)
    .execute(pool)
    .await
    .unwrap();
    member_id
}

/// The **Member** id each departure still holds, from the latest departure to the earliest.
async fn departed_member_ids(pool: &PgPool) -> Vec<Option<Uuid>> {
    sqlx::query_scalar("SELECT member_id FROM departures ORDER BY departed_at DESC")
        .fetch_all(pool)
        .await
        .unwrap()
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_cleanup_clears_the_member_id_of_a_departure_after_8_days_and_not_sooner(pool: PgPool) {
    let today = departed(&pool, "0 days").await;
    let almost_due = departed(&pool, "8 days -1 minute").await;
    departed(&pool, "8 days 1 minute").await;
    departed(&pool, "400 days").await;

    api::clean_up(&pool, &common::empty_store(), &common::block_list_key())
        .await
        .unwrap();

    assert_eq!(
        departed_member_ids(&pool).await,
        [Some(today), Some(almost_due), None, None]
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_cleanup_deletes_a_departure_after_5_years_and_not_sooner(pool: PgPool) {
    departed(&pool, "8 days 1 minute").await;
    departed(&pool, "5 years -1 day").await;
    departed(&pool, "5 years 3 days").await;
    departed(&pool, "9 years").await;

    api::clean_up(&pool, &common::empty_store(), &common::block_list_key())
        .await
        .unwrap();

    assert_eq!(departed_member_ids(&pool).await, [None, None]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_cleanup_leaves_the_departure_of_a_member_who_just_left(pool: PgPool) {
    let jose = logged_in_member(&pool, "José").await;
    leave(&pool, &jose.cookie).await;

    api::clean_up(&pool, &common::empty_store(), &common::block_list_key())
        .await
        .unwrap();

    assert_eq!(
        departed_member_ids(&pool).await,
        [Some(jose.member.id().as_uuid())]
    );
    assert_eq!(
        count(&pool, "SELECT count(*) FROM retired_usernames").await,
        1
    );
}

/// The tables of Member login, in an order in which a restore can fill them, with the block
/// list, the **Problems**, which name who posted them, the **Votes**, the **Solutions**, what each
/// is said to address and by whom, the checks of **Repositories**, the log of statements and the
/// records of **Removed** posts, which name who posted them too; the departures come last.
const TABLES: [&str; 15] = [
    "members",
    "logins",
    "sessions",
    "login_attempts",
    "sent_login_codes",
    "retired_usernames",
    "block_list",
    "problems",
    "votes",
    "solutions",
    "solution_addresses_problem",
    "repository_checks",
    "address_statements",
    "removed_posts",
    "departures",
];

/// Every row of `table` as one JSON array in a fixed order, each row read as `row`, an
/// expression over the row `t`.
async fn rows_of(pool: &PgPool, table: &str, row: &str) -> String {
    let sql =
        format!("SELECT coalesce(jsonb_agg({row} ORDER BY {row}), '[]')::text FROM {table} t");
    sqlx::query_scalar(sqlx::AssertSqlSafe(sql))
        .fetch_one(pool)
        .await
        .unwrap()
}

/// A backup of the database: every row of each of [`TABLES`].
async fn back_up(pool: &PgPool) -> Vec<String> {
    let mut backup = Vec::new();
    for table in TABLES {
        backup.push(rows_of(pool, table, "to_jsonb(t)").await);
    }
    backup
}

/// Puts the rows of `table` in `backup` back, beside whatever the table holds.
async fn insert_rows(pool: &PgPool, table: &str, backup: &[String]) {
    let index = TABLES.iter().position(|name| *name == table).unwrap();
    common::restore_rows(pool, table, &backup[index]).await;
}

/// Restores `backup`: what the database holds is replaced by what it held then.
async fn restore(pool: &PgPool, backup: &[String]) {
    for table in TABLES.iter().rev() {
        let sql = format!("DELETE FROM {table}");
        sqlx::query(sqlx::AssertSqlSafe(sql))
            .execute(pool)
            .await
            .unwrap();
    }
    for table in TABLES {
        insert_rows(pool, table, backup).await;
    }
}

/// What the database holds: every row of each of [`TABLES`]. A departure is read without
/// its own key, which is drawn anew when it is recorded again.
async fn state(pool: &PgPool) -> Vec<String> {
    let mut state = back_up(pool).await;
    state.pop();
    state.push(rows_of(pool, "departures", "to_jsonb(t) - 'id'").await);
    state
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn reapplying_the_saved_departures_to_a_restored_backup_leaves_the_database_as_the_leave_did(
    pool: PgPool,
) {
    let jose = member_with_a_row_in_every_table(&pool, "José").await;
    member_with_a_row_in_every_table(&pool, "bea").await;
    let backup = back_up(&pool).await;
    leave(&pool, &jose.cookie).await;
    let after_the_leave = state(&pool).await;
    let saved = api::list_departures(&pool).await.unwrap();
    restore(&pool, &backup).await;
    assert_eq!(kept_of(&pool, &jose).await, (4, 5, false, 0));

    let reapplied = api::reapply_leaves(&pool, &common::block_list_key(), &saved)
        .await
        .unwrap();

    assert_eq!(reapplied.listed, 1);
    assert_eq!(reapplied.erased_again, 1);
    assert_eq!(kept_of(&pool, &jose).await, (0, 0, true, 1));
    assert_eq!(state(&pool).await, after_the_leave);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn reapplying_a_leave_to_a_restored_backup_leaves_the_problems_posted_by_nobody_again(
    pool: PgPool,
) {
    let jose = logged_in_member(&pool, "José").await;
    let bea = logged_in_member(&pool, "bea").await;
    let joses = a_problem_posted_by(&pool, &jose).await;
    a_problem_posted_by(&pool, &bea).await;
    let backup = back_up(&pool).await;
    leave(&pool, &jose.cookie).await;
    let after_the_leave = posters(&pool).await;
    let saved = api::list_departures(&pool).await.unwrap();
    restore(&pool, &backup).await;
    assert!(
        posters(&pool)
            .await
            .contains(&(joses, Some(jose.member.id().as_uuid())))
    );

    api::reapply_leaves(&pool, &common::block_list_key(), &saved)
        .await
        .unwrap();

    assert!(after_the_leave.contains(&(joses, None)));
    assert_eq!(posters(&pool).await, after_the_leave);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn reapplying_a_leave_to_a_restored_backup_clears_the_member_from_the_records_again(
    pool: PgPool,
) {
    let (jose, _) = removals_by_both(&pool).await;
    let backup = back_up(&pool).await;
    leave(&pool, &jose.cookie).await;
    let after_the_leave = removal_posters(&pool).await;
    let saved = api::list_departures(&pool).await.unwrap();
    restore(&pool, &backup).await;
    assert_eq!(
        removal_posters(&pool).await[0],
        (1, Some(jose.member.id().as_uuid()))
    );

    api::reapply_leaves(&pool, &common::block_list_key(), &saved)
        .await
        .unwrap();

    assert_eq!(after_the_leave[0], (1, None));
    assert_eq!(removal_posters(&pool).await, after_the_leave);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn reapplying_a_leave_to_a_restored_backup_deletes_the_members_votes_again(pool: PgPool) {
    let jose = logged_in_member(&pool, "José").await;
    let bea = logged_in_member(&pool, "bea").await;
    let problems = votes_by_both(&pool, &jose, &bea).await;
    let backup = back_up(&pool).await;
    leave(&pool, &jose.cookie).await;
    let saved = api::list_departures(&pool).await.unwrap();
    restore(&pool, &backup).await;
    assert_eq!(votes(&pool).await.len(), 4);

    api::reapply_leaves(&pool, &common::block_list_key(), &saved)
        .await
        .unwrap();

    assert_eq!(votes(&pool).await, beas_votes(&bea, problems));
}

/// A **Solution** posted by the **Member** `member`, who said that it addresses `problem`, beside
/// a check of a **Repository** and a row of the log of statements, both theirs.
async fn a_solution_posted_by(pool: &PgPool, member: &LoggedIn, problem: Uuid) {
    let id = member.member.id().as_uuid();
    sqlx::query(
        "WITH solution AS (
             INSERT INTO solutions (host, host_repository_id, path, name, description, posted_by,
                                    created_at, updated_at)
             SELECT 'github.com', count(*) + 1, 'otra/mapa', 'Mapa', 'Muestra.', $1, now(), now()
             FROM solutions
             RETURNING id
         )
         INSERT INTO solution_addresses_problem (solution_id, problem_id, said_by, said_at)
         SELECT id, $2, $1, now() FROM solution",
    )
    .bind(id)
    .bind(problem)
    .execute(pool)
    .await
    .unwrap();
    for insert in [
        "INSERT INTO repository_checks (member_id, checked_at, host, asked_path)
         VALUES ($1, now(), 'github.com', 'otra/mapa')",
        "INSERT INTO address_statements (member_id, said_at) VALUES ($1, now())",
    ] {
        sqlx::query(insert).bind(id).execute(pool).await.unwrap();
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn reapplying_a_leave_to_a_restored_backup_clears_the_member_from_solutions_again(
    pool: PgPool,
) {
    let jose = logged_in_member(&pool, "José").await;
    let bea = logged_in_member(&pool, "bea").await;
    let problem = a_problem_posted_by(&pool, &bea).await;
    a_solution_posted_by(&pool, &jose, problem).await;
    a_solution_posted_by(&pool, &bea, problem).await;
    let backup = back_up(&pool).await;
    leave(&pool, &jose.cookie).await;
    let after_the_leave = state(&pool).await;
    let saved = api::list_departures(&pool).await.unwrap();
    restore(&pool, &backup).await;
    let joses_id = jose.member.id().to_string();
    let naming_jose = |tables: &[String]| {
        TABLES
            .into_iter()
            .zip(tables)
            .filter(|(_, rows)| rows.contains(&joses_id))
            .map(|(table, _)| table)
            .collect::<Vec<_>>()
    };
    assert_eq!(
        naming_jose(&back_up(&pool).await),
        [
            "members",
            "logins",
            "sessions",
            "solutions",
            "solution_addresses_problem",
            "repository_checks",
            "address_statements",
        ]
    );

    api::reapply_leaves(&pool, &common::block_list_key(), &saved)
        .await
        .unwrap();

    assert_eq!(naming_jose(&after_the_leave), ["departures"]);
    assert_eq!(state(&pool).await, after_the_leave);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_member_whose_rows_come_back_beside_their_departure_is_erased_with_no_second_record(
    pool: PgPool,
) {
    let jose = member_with_a_row_in_every_table(&pool, "José").await;
    let backup = back_up(&pool).await;
    leave(&pool, &jose.cookie).await;
    let after_the_leave = back_up(&pool).await;
    let saved = api::list_departures(&pool).await.unwrap();
    for table in &TABLES[..5] {
        insert_rows(&pool, table, &backup).await;
    }
    assert_eq!(kept_of(&pool, &jose).await, (4, 5, true, 1));

    api::reapply_leaves(&pool, &common::block_list_key(), &saved)
        .await
        .unwrap();

    assert_eq!(back_up(&pool).await, after_the_leave);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn reapplying_the_leave_of_a_blocked_member_lists_their_login_as_the_leave_did(pool: PgPool) {
    let jose = member_with_a_row_in_every_table(&pool, "José").await;
    let blocked = api::MemberToBlock::read("José", "personal-data", None).unwrap();
    api::block_by_username(&pool, &common::block_list_key(), &blocked)
        .await
        .unwrap();
    let backup = back_up(&pool).await;
    leave(&pool, &jose.cookie).await;
    let after_the_leave = state(&pool).await;
    let saved = api::list_departures(&pool).await.unwrap();
    restore(&pool, &backup).await;
    assert_eq!(count(&pool, "SELECT count(*) FROM block_list").await, 0);

    api::reapply_leaves(&pool, &common::block_list_key(), &saved)
        .await
        .unwrap();

    assert_eq!(count(&pool, "SELECT count(*) FROM block_list").await, 1);
    assert_eq!(state(&pool).await, after_the_leave);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn reapplying_the_leaves_twice_changes_nothing_more(pool: PgPool) {
    let jose = member_with_a_row_in_every_table(&pool, "José").await;
    member_with_a_row_in_every_table(&pool, "bea").await;
    let backup = back_up(&pool).await;
    leave(&pool, &jose.cookie).await;
    let saved = api::list_departures(&pool).await.unwrap();
    restore(&pool, &backup).await;
    api::reapply_leaves(&pool, &common::block_list_key(), &saved)
        .await
        .unwrap();
    let after_the_first_run = back_up(&pool).await;

    let again = api::reapply_leaves(&pool, &common::block_list_key(), &saved)
        .await
        .unwrap();

    assert_eq!(again.listed, 1);
    assert_eq!(again.erased_again, 0);
    assert_eq!(back_up(&pool).await, after_the_first_run);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn reapplying_the_leaves_touches_no_leave_the_backup_already_holds(pool: PgPool) {
    let jose = member_with_a_row_in_every_table(&pool, "José").await;
    leave(&pool, &jose.cookie).await;
    let backup = back_up(&pool).await;
    let saved = api::list_departures(&pool).await.unwrap();
    restore(&pool, &backup).await;

    let reapplied = api::reapply_leaves(&pool, &common::block_list_key(), &saved)
        .await
        .unwrap();

    assert_eq!(reapplied.erased_again, 0);
    assert_eq!(back_up(&pool).await, backup);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_departure_of_a_member_who_joined_after_the_backup_is_recorded_again(pool: PgPool) {
    member_with_a_row_in_every_table(&pool, "bea").await;
    let backup = back_up(&pool).await;
    let jose = logged_in_member(&pool, "José").await;
    leave(&pool, &jose.cookie).await;
    let departures_after_the_leave = rows_of(&pool, "departures", "to_jsonb(t) - 'id'").await;
    let saved = api::list_departures(&pool).await.unwrap();
    restore(&pool, &backup).await;

    let reapplied = api::reapply_leaves(&pool, &common::block_list_key(), &saved)
        .await
        .unwrap();

    assert_eq!(reapplied.listed, 1);
    assert_eq!(reapplied.erased_again, 0);
    assert_eq!(
        rows_of(&pool, "departures", "to_jsonb(t) - 'id'").await,
        departures_after_the_leave
    );
    assert_eq!(count(&pool, "SELECT count(*) FROM members").await, 1);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_departures_list_with_a_line_that_cannot_be_read_changes_nothing(pool: PgPool) {
    let jose = member_with_a_row_in_every_table(&pool, "José").await;
    let backup = back_up(&pool).await;
    leave(&pool, &jose.cookie).await;
    let saved = api::list_departures(&pool).await.unwrap();
    restore(&pool, &backup).await;
    let no_time = format!("{saved}\n{}\n", jose.member.id());

    let refused = api::reapply_leaves(&pool, &common::block_list_key(), &no_time).await;

    assert!(matches!(
        refused,
        Err(api::ReapplyLeavesError::UnreadableLine(3))
    ));
    assert_eq!(back_up(&pool).await, backup);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn an_empty_departures_list_changes_nothing(pool: PgPool) {
    member_with_a_row_in_every_table(&pool, "José").await;
    let before = back_up(&pool).await;

    let reapplied = api::reapply_leaves(&pool, &common::block_list_key(), "\n")
        .await
        .unwrap();

    assert_eq!(reapplied.listed, 0);
    assert_eq!(back_up(&pool).await, before);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_departures_list_holds_each_departure_that_still_has_its_member_id(pool: PgPool) {
    departed(&pool, "9 days").await;
    let earlier = departed(&pool, "2 days").await;
    let later = departed(&pool, "1 day").await;
    api::clean_up(&pool, &common::empty_store(), &common::block_list_key())
        .await
        .unwrap();

    let list = api::list_departures(&pool).await.unwrap();

    let lines: Vec<&str> = list.lines().collect();
    let [first, second] = lines.as_slice() else {
        panic!("expected two departures, got {list:?}");
    };
    assert!(first.starts_with(&format!("{earlier} 20")), "{first}");
    assert!(second.starts_with(&format!("{later} 20")), "{second}");
    assert!(list.ends_with('\n'));
}
