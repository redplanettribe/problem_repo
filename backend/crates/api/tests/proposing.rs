//! A **Member** proposing a **Solution** for a **Problem**, on a freshly migrated Postgres per
//! test with the sample **Repositories** in the hosts' place: the first step, which checks a
//! **Repository** with its host, where it sends the browser and what it keeps; the read the
//! second step shows; and the hourly cleanup of the checks.
//!
//! A row of `repository_checks` is stored before a host is asked, so the tests count the rows to
//! see that no host was asked. Time moves by rewriting rows; nothing sleeps. What a check leaves in
//! the logs is in `proposing_logging.rs`.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use api::{MemberToBlock, block_by_username};
use axum::body::Body;
use axum::http::{Method, Request, StatusCode, header};
use serde_json::{Value, json};
use sqlx::PgPool;

use common::{
    LoggedIn, NODE_PEER, Site, TestResponse, empty_store, from_the_site, hide_the_first,
    logged_in_member, percent_encoded, send,
};

const CHECK: &str = "/api/v1/problems/1/solutions/check";

/// The page of the **Problem** numbered 1.
const ITS_PAGE: &str = "/problemas/1-falta-alumbrado-en-el-parque";

/// Sample **Repositories** (CONTRIBUTING.md): one with a licence, one renamed, one that is
/// missing, one whose host never answers and one whose host is not asked, its limit spent.
const PUBLIC: &str = "https://github.com/minka-ec/mapa-basura";
const RENAMED: &str = "https://github.com/minka-ec/lluvia-quito";
const MISSING: &str = "https://github.com/minka-ec/no-existe";
const UNANSWERED: &str = "https://github.com/minka-ec/sin-respuesta";
const NOT_ASKED: &str = "https://github.com/minka-ec/limite-agotado";

/// José, logged in, and the **Problem** numbered 1, posted by Ana.
async fn jose_and_anas_problem(pool: &PgPool) -> LoggedIn {
    let ana = logged_in_member(pool, "Ana").await;
    sqlx::query(
        "INSERT INTO problems (title, description, posted_by)
         VALUES ('Falta alumbrado en el parque', 'Desde marzo no hay luz.', $1)",
    )
    .bind(ana.member.id().as_uuid())
    .execute(pool)
    .await
    .unwrap();
    logged_in_member(pool, "José").await
}

/// Makes `member` the one the **Problem** numbered 1 was posted by.
async fn give_the_problem_to(pool: &PgPool, member: &LoggedIn) {
    sqlx::query("UPDATE problems SET posted_by = $1 WHERE number = 1")
        .bind(member.member.id().as_uuid())
        .execute(pool)
        .await
        .unwrap();
}

/// A browser on the site posting `repository` to `uri`, as `cookie`'s Member.
fn giving(uri: &str, repository: &str, cookie: Option<&str>) -> Request<Body> {
    let mut request = from_the_site(Method::POST, uri)
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded");
    if let Some(cookie) = cookie {
        request = request.header(header::COOKIE, cookie);
    }
    request
        .body(Body::from(format!(
            "repository={}",
            percent_encoded(repository)
        )))
        .unwrap()
}

/// `member` gives `repository` in the block on the page of the **Problem** numbered 1.
async fn check(pool: &PgPool, member: &LoggedIn, repository: &str) -> TestResponse {
    Site::new(pool)
        .send_from(NODE_PEER, giving(CHECK, repository, Some(&member.cookie)))
        .await
}

/// What step two of proposing `repository` shows `member`.
async fn proposal(pool: &PgPool, member: &LoggedIn, repository: &str) -> TestResponse {
    let uri = format!(
        "/api/v1/problems/1/solutions/proposal?repository={}",
        percent_encoded(repository)
    );
    send(pool, Method::GET, &uri, Some(&member.cookie)).await
}

/// What step two shows when the **Member** must check the **Repository** again.
fn lapsed() -> Value {
    json!({ "refusal": "repositorio-vencido", "repository": null, "solution": null })
}

/// How many checks the site keeps.
async fn checks_kept(pool: &PgPool) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM repository_checks")
        .fetch_one(pool)
        .await
        .unwrap()
}

/// Keeps `count` checks by `member` that found nothing, asked for `ago` (Postgres syntax).
async fn with_checks(pool: &PgPool, member: &LoggedIn, count: i32, ago: &str) {
    sqlx::query(
        "INSERT INTO repository_checks (member_id, checked_at, host, asked_path)
         SELECT $1, now() - $3::interval, 'github.com', 'minka-ec/no-existe'
         FROM generate_series(1, $2)",
    )
    .bind(member.member.id().as_uuid())
    .bind(count)
    .bind(ago)
    .execute(pool)
    .await
    .unwrap();
}

/// What `backend problem unhide --number 1` runs.
async fn show_the_first(pool: &PgPool) {
    api::unhide_problem_by_number(pool, api::problem_number_given("1").unwrap())
        .await
        .unwrap();
}

/// Lets `interval` (Postgres syntax) pass for every check.
async fn let_checks_age(pool: &PgPool, interval: &str) {
    sqlx::query("UPDATE repository_checks SET checked_at = checked_at - $1::interval")
        .bind(interval)
        .execute(pool)
        .await
        .unwrap();
}

fn assert_sent_to(response: &TestResponse, location: &str) {
    assert_eq!(response.status, StatusCode::SEE_OTHER);
    assert_eq!(response.header(header::LOCATION), location);
}

/// The browser is back at the block of the **Problem's** page with `error`.
fn assert_refused(response: &TestResponse, error: &str) {
    assert_sent_to(response, &format!("{ITS_PAGE}?error={error}#proponer"));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_public_repository_leads_to_step_two_and_keeps_one_check_for_the_member(pool: PgPool) {
    let jose = jose_and_anas_problem(&pool).await;

    let response = check(&pool, &jose, "github.com/Minka-EC/mapa-basura.git").await;

    assert_sent_to(
        &response,
        &format!(
            "{ITS_PAGE}/proponer?repositorio=https%3A%2F%2Fgithub.com%2Fminka-ec%2Fmapa-basura"
        ),
    );
    let kept: Vec<(uuid::Uuid, String, i64, String, String)> = sqlx::query_as(
        "SELECT member_id, host, host_repository_id, path, licence FROM repository_checks",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(
        kept,
        [(
            jose.member.id().as_uuid(),
            "github.com".to_owned(),
            900_000_001,
            "minka-ec/mapa-basura".to_owned(),
            "AGPL-3.0".to_owned(),
        )]
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_member_may_check_a_repository_for_a_problem_they_posted(pool: PgPool) {
    let jose = jose_and_anas_problem(&pool).await;
    give_the_problem_to(&pool, &jose).await;

    let response = check(&pool, &jose, PUBLIC).await;

    assert!(
        response
            .header(header::LOCATION)
            .starts_with(&format!("{ITS_PAGE}/proponer?"))
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn each_refusal_of_a_repository_returns_to_the_block_with_its_code(pool: PgPool) {
    let jose = jose_and_anas_problem(&pool).await;

    for typed in [
        "https://bitbucket.org/minka-ec/mapa-basura",
        "https://github.com.example.org/minka-ec/mapa-basura",
        "git@github.com:minka-ec/mapa-basura.git",
        "un mapa de la basura",
        "",
    ] {
        assert_refused(&check(&pool, &jose, typed).await, "repositorio-otro-sitio");
    }
    assert_eq!(checks_kept(&pool).await, 0, "no host was asked");
    let missing = check(&pool, &jose, MISSING).await;
    let unanswered = check(&pool, &jose, UNANSWERED).await;

    assert_refused(&missing, "repositorio-no-encontrado");
    assert_refused(&unanswered, "repositorio-sin-respuesta");
    assert_eq!(checks_kept(&pool).await, 2, "both hosts were asked");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_form_with_no_address_is_text_that_is_no_address(pool: PgPool) {
    let jose = jose_and_anas_problem(&pool).await;
    let request = from_the_site(Method::POST, CHECK)
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .header(header::COOKIE, &jose.cookie)
        .body(Body::empty())
        .unwrap();

    let response = Site::new(&pool).send_from(NODE_PEER, request).await;

    assert_refused(&response, "repositorio-otro-sitio");
}

/// Everything is wrong at first, and each step puts right what the one before was refused for,
/// so each refusal wins over all that come after it.
#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_first_check_that_fails_answers(pool: PgPool) {
    let jose = jose_and_anas_problem(&pool).await;
    let site = Site::new(&pool);
    with_checks(&pool, &jose, 20, "1 hour").await;
    sqlx::query("UPDATE members SET consent_version = consent_version - 1 WHERE id = $1")
        .bind(jose.member.id().as_uuid())
        .execute(&pool)
        .await
        .unwrap();
    let block = MemberToBlock::read("jose", "spam", None).unwrap();
    block_by_username(&pool, &common::block_list_key(), &block)
        .await
        .unwrap();
    hide_the_first(&pool).await;

    let logged_out = site.send_from(NODE_PEER, giving(CHECK, "no", None)).await;
    assert_sent_to(&logged_out, "/entrar?destino=solucion-para-1");

    let on_an_older_notice = check(&pool, &jose, "no").await;
    assert_sent_to(&on_an_older_notice, "/privacidad/aceptar");

    sqlx::query("UPDATE members SET consent_version = consent_version + 1 WHERE id = $1")
        .bind(jose.member.id().as_uuid())
        .execute(&pool)
        .await
        .unwrap();
    // Only the page of a Problem the Member can see has the block that says they are Blocked.
    show_the_first(&pool).await;
    assert_refused(&check(&pool, &jose, "no").await, "bloqueado");

    api::unblock_by_username(&pool, &common::block_list_key(), "jose")
        .await
        .unwrap();
    hide_the_first(&pool).await;
    assert_sent_to(&check(&pool, &jose, "no").await, "/problemas/1");

    show_the_first(&pool).await;
    assert_refused(&check(&pool, &jose, "no").await, "repositorio-otro-sitio");

    assert_refused(
        &check(&pool, &jose, MISSING).await,
        "limite-comprobaciones&horas=23",
    );
    assert_eq!(checks_kept(&pool).await, 20, "no host was asked");

    let_checks_age(&pool, "1 day").await;
    assert_refused(
        &check(&pool, &jose, MISSING).await,
        "repositorio-no-encontrado",
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_problem_nobody_can_see_is_not_found_and_no_host_is_asked(pool: PgPool) {
    let jose = jose_and_anas_problem(&pool).await;
    give_the_problem_to(&pool, &jose).await;
    let asked_for = |number: &str| {
        giving(
            &format!("/api/v1/problems/{number}/solutions/check"),
            PUBLIC,
            Some(&jose.cookie),
        )
    };
    let site = Site::new(&pool);

    let unknown = site.send_from(NODE_PEER, asked_for("2")).await;
    let no_number = site.send_from(NODE_PEER, asked_for("uno")).await;
    hide_the_first(&pool).await;
    let hidden_from_its_poster = check(&pool, &jose, PUBLIC).await;
    let remove = from_the_site(Method::POST, "/api/v1/problems/1/remove")
        .header(header::COOKIE, &jose.cookie)
        .body(Body::empty())
        .unwrap();
    site.send_from(NODE_PEER, remove).await;
    let removed = check(&pool, &jose, PUBLIC).await;

    assert_sent_to(&unknown, "/problemas/2");
    assert_eq!(no_number.status, StatusCode::NOT_FOUND);
    assert_sent_to(&hidden_from_its_poster, "/problemas/1");
    assert_sent_to(&removed, "/problemas/1");
    assert_eq!(checks_kept(&pool).await, 0);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_20th_check_of_a_day_is_allowed_and_the_21st_is_refused_with_its_wait(pool: PgPool) {
    let jose = jose_and_anas_problem(&pool).await;
    with_checks(&pool, &jose, 5, "25 hours").await;
    with_checks(&pool, &jose, 1, "23 hours 30 minutes").await;
    with_checks(&pool, &jose, 17, "2 hours").await;

    let nineteenth = check(&pool, &jose, MISSING).await;
    let twentieth = check(&pool, &jose, PUBLIC).await;
    let next = check(&pool, &jose, PUBLIC).await;

    assert_refused(&nineteenth, "repositorio-no-encontrado");
    assert!(twentieth.header(header::LOCATION).contains("/proponer?"));
    assert_refused(&next, "limite-comprobaciones&minutos=30");
    assert_eq!(checks_kept(&pool).await, 25, "the 21st asked no host");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_check_whose_host_was_not_asked_spends_none_of_the_20(pool: PgPool) {
    let jose = jose_and_anas_problem(&pool).await;
    with_checks(&pool, &jose, 19, "1 hour").await;

    for _ in 0..2 {
        let not_asked = check(&pool, &jose, NOT_ASKED).await;

        assert_refused(&not_asked, "repositorio-sin-respuesta");
        assert_eq!(checks_kept(&pool).await, 19);
    }
    let unanswered = check(&pool, &jose, UNANSWERED).await;

    assert_refused(&unanswered, "repositorio-sin-respuesta");
    assert_eq!(checks_kept(&pool).await, 20);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn two_checks_at_once_do_not_both_take_the_last_place(pool: PgPool) {
    let jose = jose_and_anas_problem(&pool).await;
    with_checks(&pool, &jose, 19, "2 hours").await;

    let (one, other) = tokio::join!(check(&pool, &jose, PUBLIC), check(&pool, &jose, PUBLIC));

    let refused = [one, other]
        .iter()
        .filter(|response| {
            response
                .header(header::LOCATION)
                .contains("limite-comprobaciones")
        })
        .count();
    assert_eq!(refused, 1);
    assert_eq!(checks_kept(&pool).await, 20);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn step_two_shows_the_repository_as_its_host_described_it(pool: PgPool) {
    let jose = jose_and_anas_problem(&pool).await;
    check(&pool, &jose, PUBLIC).await;
    check(&pool, &jose, "https://codeberg.org/minka-ec/cortes-de-agua").await;

    let with_a_licence = proposal(&pool, &jose, PUBLIC).await;
    let without = proposal(&pool, &jose, "https://codeberg.org/minka-ec/cortes-de-agua").await;

    assert_eq!(with_a_licence.status, StatusCode::OK);
    assert_eq!(
        with_a_licence.body,
        json!({
            "refusal": null,
            "repository": {
                "host": "github.com",
                "path": "minka-ec/mapa-basura",
                "licence": "AGPL-3.0",
            },
            "solution": null,
        })
    );
    assert_eq!(
        without.body["repository"],
        json!({ "host": "codeberg.org", "path": "minka-ec/cortes-de-agua", "licence": null })
    );
    assert_eq!(checks_kept(&pool).await, 2, "the reads asked no host");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn step_two_finds_a_renamed_repository_by_either_path(pool: PgPool) {
    let jose = jose_and_anas_problem(&pool).await;

    let checked = check(&pool, &jose, RENAMED).await;

    assert_sent_to(
        &checked,
        &format!(
            "{ITS_PAGE}/proponer?repositorio=https%3A%2F%2Fgithub.com%2Fminka-ec%2Falertas-de-lluvia"
        ),
    );
    for address in [RENAMED, "https://github.com/Minka-ec/alertas-de-lluvia"] {
        let read = proposal(&pool, &jose, address).await;
        assert_eq!(
            read.body["repository"]["path"], "minka-ec/alertas-de-lluvia",
            "{address}"
        );
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn step_two_has_nothing_to_show_without_the_members_own_check_of_the_last_hour(pool: PgPool) {
    let jose = jose_and_anas_problem(&pool).await;
    let vecina = logged_in_member(&pool, "Vecina").await;
    check(&pool, &jose, PUBLIC).await;
    check(&pool, &jose, MISSING).await;
    check(&pool, &jose, UNANSWERED).await;

    let another_members = proposal(&pool, &vecina, PUBLIC).await;

    assert_eq!(another_members.status, StatusCode::OK);
    assert_eq!(another_members.body, lapsed());
    for address in [
        MISSING,
        UNANSWERED,
        "https://gitlab.com/minka-ec/mapa-basura",
        "no",
        "",
    ] {
        assert_eq!(
            proposal(&pool, &jose, address).await.body,
            lapsed(),
            "{address:?}"
        );
    }
    let_checks_age(&pool, "59 minutes").await;
    assert_eq!(
        proposal(&pool, &jose, PUBLIC).await.body["refusal"],
        Value::Null
    );
    let_checks_age(&pool, "1 minute").await;
    assert_eq!(proposal(&pool, &jose, PUBLIC).await.body, lapsed());
    assert_eq!(checks_kept(&pool).await, 3, "no read asked a host");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn step_two_needs_a_member_and_a_problem_anyone_can_see(pool: PgPool) {
    let jose = jose_and_anas_problem(&pool).await;
    check(&pool, &jose, PUBLIC).await;

    let logged_out = send(
        &pool,
        Method::GET,
        "/api/v1/problems/1/solutions/proposal?repository=",
        None,
    )
    .await;
    hide_the_first(&pool).await;
    let hidden = proposal(&pool, &jose, PUBLIC).await;

    assert_eq!(logged_out.status, StatusCode::UNAUTHORIZED);
    assert_eq!(hidden.status, StatusCode::NOT_FOUND);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_hourly_cleanup_deletes_the_checks_older_than_a_day_and_keeps_newer_ones(pool: PgPool) {
    let jose = jose_and_anas_problem(&pool).await;
    with_checks(&pool, &jose, 3, "24 hours 1 minute").await;
    with_checks(&pool, &jose, 2, "23 hours 59 minutes").await;
    check(&pool, &jose, PUBLIC).await;

    api::clean_up(&pool, &empty_store(), &common::block_list_key())
        .await
        .unwrap();

    assert_eq!(checks_kept(&pool).await, 3);
    assert_eq!(
        proposal(&pool, &jose, PUBLIC).await.body["refusal"],
        Value::Null
    );
}
