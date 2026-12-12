//! A **Member** posting a **Problem**, on a freshly migrated Postgres per test: the form route,
//! where it sends the browser, and what the `problems` table keeps.
//!
//! Time moves by rewriting when a stored **Problem** was posted; nothing sleeps.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use api::{MemberToBlock, block_by_username};
use axum::body::Body;
use axum::http::{Method, Request, StatusCode, header};
use serde_json::json;
use sqlx::PgPool;
use time::OffsetDateTime;
use uuid::Uuid;

use common::{LoggedIn, NODE_PEER, Site, TestResponse, from_the_site, logged_in_member, send};

const POST: &str = "/api/v1/problems";
const FORM: &str = "application/x-www-form-urlencoded";

/// A Problem as a browser writes the form's body, with a Place.
const STREETLIGHTS: &str = "title=Falta+alumbrado+en+el+parque\
                            &description=Desde+marzo+no+hay+luz.\
                            &place=Chillogallo%2C+Quito";

/// The page of the first Problem posted, titled as [`STREETLIGHTS`] is.
const FIRST_PAGE: &str = "/problemas/1-falta-alumbrado-en-el-parque";

/// A browser on the site posting the form at `/publicar` with `body`, as `cookie`'s Member.
fn posting(body: &str, cookie: Option<&str>) -> Request<Body> {
    let mut request = from_the_site(Method::POST, POST).header(header::CONTENT_TYPE, FORM);
    if let Some(cookie) = cookie {
        request = request.header(header::COOKIE, cookie);
    }
    request.body(Body::from(body.to_owned())).unwrap()
}

async fn post_as(pool: &PgPool, member: &LoggedIn, body: &str) -> TestResponse {
    Site::new(pool)
        .send_from(NODE_PEER, posting(body, Some(&member.cookie)))
        .await
}

/// A stored Problem: its title, description, Place and who it was posted by.
type StoredProblem = (String, String, Option<String>, Option<Uuid>);

async fn stored_problems(pool: &PgPool) -> Vec<StoredProblem> {
    sqlx::query_as("SELECT title, description, place, posted_by FROM problems ORDER BY number")
        .fetch_all(pool)
        .await
        .unwrap()
}

async fn problem_count(pool: &PgPool) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM problems")
        .fetch_one(pool)
        .await
        .unwrap()
}

/// Lets `interval` (Postgres syntax, such as `10 minutes`) pass for every stored Problem, by
/// moving when it was posted that far into the past.
async fn let_problems_age(pool: &PgPool, interval: &str) {
    sqlx::query(
        "UPDATE problems
         SET created_at = created_at - $1::interval, updated_at = updated_at - $1::interval",
    )
    .bind(interval)
    .execute(pool)
    .await
    .unwrap();
}

fn assert_sent_to(response: &TestResponse, location: &str) {
    assert_eq!(response.status, StatusCode::SEE_OTHER);
    assert_eq!(response.header(header::LOCATION), location);
}

/// The browser is sent to the first Problem's page, which says it was posted.
fn assert_sent_to_the_first_problem(response: &TestResponse) {
    assert_sent_to(response, &format!("{FIRST_PAGE}?aviso=publicado"));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_members_problem_is_stored_with_its_place_and_who_posted_it_and_answered_with_its_page(
    pool: PgPool,
) {
    let jose = logged_in_member(&pool, "José").await;
    let before = OffsetDateTime::now_utc();

    let response = post_as(&pool, &jose, STREETLIGHTS).await;

    assert_sent_to_the_first_problem(&response);
    assert_eq!(
        stored_problems(&pool).await,
        [(
            "Falta alumbrado en el parque".to_owned(),
            "Desde marzo no hay luz.".to_owned(),
            Some("Chillogallo, Quito".to_owned()),
            Some(jose.member.id().as_uuid()),
        )]
    );
    let (id, created_at, updated_at): (Uuid, OffsetDateTime, OffsetDateTime) =
        sqlx::query_as("SELECT id, created_at, updated_at FROM problems")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(id.get_version_num(), 7, "the handler issues a UUIDv7");
    assert!(created_at >= before - time::Duration::milliseconds(1));
    assert_eq!(updated_at, created_at);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_posted_problem_is_read_on_its_page_and_in_the_list_with_its_place_and_username(
    pool: PgPool,
) {
    let jose = logged_in_member(&pool, "José").await;
    post_as(&pool, &jose, STREETLIGHTS).await;

    let read = send(&pool, Method::GET, "/api/v1/problems/1", None).await;
    let list = send(&pool, Method::GET, "/api/v1/problems", None).await;

    assert_eq!(read.status, StatusCode::OK);
    assert_eq!(read.body["title"], json!("Falta alumbrado en el parque"));
    assert_eq!(read.body["place"], json!("Chillogallo, Quito"));
    assert_eq!(read.body["postedBy"], json!("José"));
    assert_eq!(list.body["total"], json!(1));
    assert_eq!(list.body["items"][0]["postedBy"], json!("José"));
    assert_eq!(list.body["items"][0]["place"], json!("Chillogallo, Quito"));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_problem_is_stored_cleaned(pool: PgPool) {
    let jose = logged_in_member(&pool, "José").await;
    let body = "title=++Falta++alumbrado%0Aen+el+parque++\
                &description=++Desde+marzo.%0D%0A%0D%0A%0D%0A%0D%0ANo+hay+luz.++%0D%0A\
                &place=+Chillogallo%2C+++Quito+";

    let response = post_as(&pool, &jose, body).await;

    assert_sent_to_the_first_problem(&response);
    let (title, description, place, _) = stored_problems(&pool).await.remove(0);
    assert_eq!(title, "Falta alumbrado en el parque");
    assert_eq!(description, "Desde marzo.\n\nNo hay luz.");
    assert_eq!(place.as_deref(), Some("Chillogallo, Quito"));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_problem_with_a_blank_or_absent_place_is_stored_with_no_place(pool: PgPool) {
    let jose = logged_in_member(&pool, "José").await;

    post_as(&pool, &jose, "title=Uno&description=Uno.&place=+++").await;
    post_as(&pool, &jose, "title=Dos&description=Dos.").await;

    let places: Vec<Option<String>> = stored_problems(&pool)
        .await
        .into_iter()
        .map(|problem| problem.2)
        .collect();
    assert_eq!(places, [None, None]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn each_broken_rule_is_answered_with_the_form_and_its_outcome_code_and_stores_nothing(
    pool: PgPool,
) {
    let jose = logged_in_member(&pool, "José").await;
    let title_too_long = "a".repeat(121);
    let description_too_long = "a".repeat(5_001);
    let place_too_long = "a".repeat(81);
    let cases = [
        ("title=+&description=Uno.".to_owned(), "titulo"),
        ("description=Uno.".to_owned(), "titulo"),
        (
            format!("title={title_too_long}&description=Uno."),
            "titulo-largo",
        ),
        ("title=Uno&description=%0D%0A+".to_owned(), "descripcion"),
        ("title=Uno".to_owned(), "descripcion"),
        (
            format!("title=Uno&description={description_too_long}"),
            "descripcion-larga",
        ),
        (
            format!("title=Uno&description=Uno.&place={place_too_long}"),
            "lugar-largo",
        ),
    ];

    for (body, outcome) in cases {
        let response = post_as(&pool, &jose, &body).await;

        assert_sent_to(&response, &format!("/publicar?error={outcome}"));
    }
    assert_eq!(problem_count(&pool).await, 0);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_blocked_members_problem_is_refused_and_stores_nothing(pool: PgPool) {
    let jose = logged_in_member(&pool, "José").await;
    let block = MemberToBlock::read("jose", "spam", None).unwrap();
    block_by_username(&pool, &common::block_list_key(), &block)
        .await
        .unwrap();

    let response = post_as(&pool, &jose, STREETLIGHTS).await;

    assert_sent_to(&response, "/publicar?error=bloqueado");
    assert_eq!(problem_count(&pool).await, 0);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_blocked_member_is_refused_before_what_they_typed_is_checked(pool: PgPool) {
    let jose = logged_in_member(&pool, "José").await;
    let block = MemberToBlock::read("jose", "other", None).unwrap();
    block_by_username(&pool, &common::block_list_key(), &block)
        .await
        .unwrap();

    let response = post_as(&pool, &jose, "title=&description=").await;

    assert_sent_to(&response, "/publicar?error=bloqueado");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_same_problem_posted_again_within_ten_minutes_leads_to_the_first_and_stores_nothing(
    pool: PgPool,
) {
    let jose = logged_in_member(&pool, "José").await;
    post_as(&pool, &jose, STREETLIGHTS).await;
    let_problems_age(&pool, "9 minutes 59 seconds").await;

    let again = post_as(&pool, &jose, STREETLIGHTS).await;

    assert_sent_to_the_first_problem(&again);
    assert_eq!(problem_count(&pool).await, 1);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_same_problem_posted_again_later_is_refused_as_a_duplicate_with_its_number(
    pool: PgPool,
) {
    let jose = logged_in_member(&pool, "José").await;
    post_as(&pool, &jose, "title=Otro&description=Otro.").await;
    post_as(&pool, &jose, STREETLIGHTS).await;
    let_problems_age(&pool, "10 minutes").await;
    let another_place = "title=Falta+alumbrado+en+el+parque\
                         &description=Desde+marzo+no+hay+luz.\
                         &place=Quitumbe";

    let again = post_as(&pool, &jose, another_place).await;

    assert_sent_to(&again, "/publicar?error=duplicado&numero=2");
    assert_eq!(problem_count(&pool).await, 2);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_hidden_problem_still_counts_as_a_duplicate(pool: PgPool) {
    let jose = logged_in_member(&pool, "José").await;
    post_as(&pool, &jose, STREETLIGHTS).await;
    let_problems_age(&pool, "1 day").await;
    sqlx::query("UPDATE problems SET hidden_at = now(), hidden_reason = 'spam'")
        .execute(&pool)
        .await
        .unwrap();

    let again = post_as(&pool, &jose, STREETLIGHTS).await;

    assert_sent_to(&again, "/publicar?error=duplicado&numero=1");
    assert_eq!(problem_count(&pool).await, 1);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_same_problem_posted_by_another_member_is_stored(pool: PgPool) {
    let jose = logged_in_member(&pool, "José").await;
    let ana = logged_in_member(&pool, "ana").await;
    post_as(&pool, &jose, STREETLIGHTS).await;

    let response = post_as(&pool, &ana, STREETLIGHTS).await;

    assert_sent_to(
        &response,
        "/problemas/2-falta-alumbrado-en-el-parque?aviso=publicado",
    );
    let posted_by: Vec<Option<Uuid>> = stored_problems(&pool)
        .await
        .into_iter()
        .map(|problem| problem.3)
        .collect();
    assert_eq!(
        posted_by,
        [
            Some(jose.member.id().as_uuid()),
            Some(ana.member.id().as_uuid())
        ]
    );
}

/// Ten at once, each its own task, as ten clicks reach the server: two joined in one task
/// were seen to run one after the other, which proves nothing.
#[sqlx::test(migrator = "api::MIGRATOR")]
async fn identical_posts_at_once_store_one_and_all_lead_to_it(pool: PgPool) {
    let jose = logged_in_member(&pool, "José").await;
    let clicks: Vec<_> = (0..10)
        .map(|_| {
            let pool = pool.clone();
            let request = posting(STREETLIGHTS, Some(&jose.cookie));
            tokio::spawn(async move { Site::new(&pool).send_from(NODE_PEER, request).await })
        })
        .collect();

    for click in clicks {
        assert_sent_to_the_first_problem(&click.await.unwrap());
    }
    assert_eq!(problem_count(&pool).await, 1);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_post_from_nobody_logged_in_is_sent_to_the_login_page_and_stores_nothing(pool: PgPool) {
    let response = Site::new(&pool)
        .send_from(NODE_PEER, posting(STREETLIGHTS, None))
        .await;

    assert_sent_to(&response, "/entrar?destino=publicar");
    assert_eq!(problem_count(&pool).await, 0);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_member_on_an_older_privacy_notice_is_sent_to_accept_it_and_stores_nothing(pool: PgPool) {
    let jose = logged_in_member(&pool, "José").await;
    sqlx::query("UPDATE members SET consent_version = consent_version - 1")
        .execute(&pool)
        .await
        .unwrap();

    let response = post_as(&pool, &jose, STREETLIGHTS).await;

    assert_sent_to(&response, "/privacidad/aceptar");
    assert_eq!(problem_count(&pool).await, 0);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_post_from_another_origin_is_refused_and_stores_nothing(pool: PgPool) {
    let jose = logged_in_member(&pool, "José").await;
    let request = Request::builder()
        .method(Method::POST)
        .uri(POST)
        .header("sec-fetch-site", "cross-site")
        .header(header::CONTENT_TYPE, FORM)
        .header(header::COOKIE, &jose.cookie)
        .body(Body::from(STREETLIGHTS))
        .unwrap();

    let response = Site::new(&pool).send_from(NODE_PEER, request).await;

    assert_eq!(response.status, StatusCode::FORBIDDEN);
    assert_eq!(problem_count(&pool).await, 0);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_body_that_is_not_a_form_is_a_bad_request(pool: PgPool) {
    let jose = logged_in_member(&pool, "José").await;
    let request = from_the_site(Method::POST, POST)
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::COOKIE, &jose.cookie)
        .body(Body::from("{}"))
        .unwrap();

    let response = Site::new(&pool).send_from(NODE_PEER, request).await;

    assert_eq!(response.status, StatusCode::BAD_REQUEST);
    assert_eq!(problem_count(&pool).await, 0);
}
