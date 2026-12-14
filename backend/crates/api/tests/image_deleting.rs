//! A **Member** deleting an **Image** of a **Problem** they posted, a maintainer erasing one
//! with `backend image remove`, and removing a Problem erasing its Images, on a freshly
//! migrated Postgres per test with the memory store: the delete route, where it sends the
//! browser, what the read and the Image's addresses answer after, and what the store holds,
//! which only the store shows.
//!
//! What a store that fails to delete leaves in the logs is in `image_delete_logging.rs`.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use api::{
    ImageCommandError, ImageToRemove, MemberToBlock, ProblemToHide, ProblemToRemove, StoreAdapter,
    block_by_username, hide_problem_by_number, remove_image_by_key, remove_problem_by_number,
};
use axum::body::Body;
use axum::http::{Method, StatusCode, header};
use domain::images::application::ObjectStore;
use serde_json::Value;
use sqlx::PgPool;

use common::{
    LoggedIn, NODE_PEER, Site, TestResponse, from_the_site, image_form, logged_in_member,
    multipart_type, picture, send,
};

/// The title of the **Problem** each test deletes from, numbered 1.
const TITLE: &str = "Falta alumbrado en el parque";

/// Where the browser is sent once an **Image** is deleted.
const DELETED: &str = "/problemas/1-falta-alumbrado-en-el-parque?aviso=foto-eliminada";

/// Where the browser is sent once an **Image** is added.
const ADDED: &str = "/problemas/1-falta-alumbrado-en-el-parque?aviso=foto-agregada";

/// A small picture, quick to clean.
const WEBP: &str = "small.webp";

/// Ana, logged in, and the **Problem** numbered 1, titled [`TITLE`], posted by her an hour ago.
async fn ana_and_her_problem(pool: &PgPool) -> LoggedIn {
    let ana = logged_in_member(pool, "Ana").await;
    problem_posted_by(pool, Some(&ana)).await;
    ana
}

/// Stores the next **Problem**, titled [`TITLE`], posted an hour ago by `poster`, or by nobody.
async fn problem_posted_by(pool: &PgPool, poster: Option<&LoggedIn>) {
    sqlx::query(
        "INSERT INTO problems (title, description, posted_by, created_at, updated_at)
         VALUES ($1, 'Desde marzo no hay luz.', $2, now() - interval '1 hour',
                 now() - interval '1 hour')",
    )
    .bind(TITLE)
    .bind(poster.map(|poster| poster.member.id().as_uuid()))
    .execute(pool)
    .await
    .unwrap();
}

/// `member` adds a small picture to the **Problem** numbered 1 of `site`, through the upload
/// route, and answers its key.
async fn add(site: &Site, member: &LoggedIn) -> String {
    let response = send_add(site, member).await;
    assert_sent_to(&response, ADDED);
    keys_read(&site.pool, Some(&member.cookie))
        .await
        .pop()
        .unwrap()
}

/// `member` sends a small picture to the **Problem** numbered 1 of `site`.
async fn send_add(site: &Site, member: &LoggedIn) -> TestResponse {
    let request = from_the_site(Method::POST, "/api/v1/problems/1/images")
        .header(header::CONTENT_TYPE, multipart_type())
        .header(header::COOKIE, &member.cookie)
        .body(Body::from(image_form("", "foto.webp", &picture(WEBP))))
        .unwrap();
    site.send_from(NODE_PEER, request).await
}

/// `cookie`'s Member, or nobody, presses "Sí, eliminar" on the **Image** keyed `key` of the
/// **Problem** at `number`.
async fn delete_at(site: &Site, number: &str, key: &str, cookie: Option<&str>) -> TestResponse {
    let mut request = from_the_site(
        Method::POST,
        &format!("/api/v1/problems/{number}/images/{key}/delete"),
    )
    .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded");
    if let Some(cookie) = cookie {
        request = request.header(header::COOKIE, cookie);
    }
    site.send_from(NODE_PEER, request.body(Body::empty()).unwrap())
        .await
}

/// `cookie`'s Member, or nobody, presses "Sí, eliminar" on the **Image** keyed `key` of the
/// **Problem** numbered 1.
async fn delete(site: &Site, key: &str, cookie: Option<&str>) -> TestResponse {
    delete_at(site, "1", key, cookie).await
}

/// The **Problem** numbered 1 as `cookie`'s Member, or nobody, reads it.
async fn read(pool: &PgPool, cookie: Option<&str>) -> Value {
    let response = send(pool, Method::GET, "/api/v1/problems/1", cookie).await;
    assert_eq!(response.status, StatusCode::OK);
    response.body
}

/// The keys of the **Images** the read of the **Problem** numbered 1 names, in upload order.
async fn keys_read(pool: &PgPool, cookie: Option<&str>) -> Vec<String> {
    read(pool, cookie).await["images"]
        .as_array()
        .unwrap()
        .iter()
        .map(|image| image["key"].as_str().unwrap().to_owned())
        .collect()
}

/// The key of every object `site`'s store holds, in order.
async fn stored_keys(site: &Site) -> Vec<String> {
    let store = StoreAdapter::Memory(site.images.clone());
    let mut keys: Vec<String> = store
        .list()
        .await
        .unwrap()
        .into_iter()
        .map(|object| object.key)
        .collect();
    keys.sort();
    keys
}

/// The two objects of the **Image** keyed `key`, in the store's order.
fn objects_of(key: &str) -> Vec<String> {
    vec![
        format!("images/{key}/1600.jpg"),
        format!("images/{key}/400.jpg"),
    ]
}

/// What each address of the **Image** keyed `key` answers `cookie`'s Member, or nobody.
async fn addresses_answer(site: &Site, key: &str, cookie: Option<&str>) -> [StatusCode; 2] {
    let mut answers = [StatusCode::OK; 2];
    for (answer, size) in answers.iter_mut().zip(["1600", "400"]) {
        let mut request = from_the_site(Method::GET, &format!("/api/v1/images/{key}/{size}.jpg"));
        if let Some(cookie) = cookie {
            request = request.header(header::COOKIE, cookie);
        }
        *answer = site
            .send_from(NODE_PEER, request.body(Body::empty()).unwrap())
            .await
            .status;
    }
    answers
}

/// How many uploads the log holds.
async fn uploads_logged(pool: &PgPool) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM picture_uploads")
        .fetch_one(pool)
        .await
        .unwrap()
}

/// When the **Problem** numbered 1 was last edited, as text, or `None`.
async fn edited_at(pool: &PgPool) -> Option<String> {
    sqlx::query_scalar("SELECT edited_at::text FROM problems WHERE number = 1")
        .fetch_one(pool)
        .await
        .unwrap()
}

/// Asserts that `response` sends the browser to `location`.
fn assert_sent_to(response: &TestResponse, location: &str) {
    assert_eq!(response.status, StatusCode::SEE_OTHER);
    assert_eq!(response.header(header::LOCATION), location);
}

/// Ends every **Member's** first day, by moving when they consented two days into the past.
async fn past_the_first_day(pool: &PgPool) {
    sqlx::query("UPDATE members SET consented_at = consented_at - interval '2 days'")
        .execute(pool)
        .await
        .unwrap();
}

async fn block(pool: &PgPool, username: &str) {
    let block = MemberToBlock::read(username, "spam", None).unwrap();
    block_by_username(pool, &common::block_list_key(), &block)
        .await
        .unwrap();
}

/// What `backend problem hide --number 1 --reason personal-data` runs.
async fn hide_the_first(pool: &PgPool) {
    let problem = ProblemToHide::read("1", "personal-data", None).unwrap();
    hide_problem_by_number(pool, &problem).await.unwrap();
}

// Deleting.

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_poster_deletes_an_image_and_it_is_gone_from_the_read_its_addresses_and_the_store(
    pool: PgPool,
) {
    let ana = ana_and_her_problem(&pool).await;
    let site = Site::new(&pool);
    let deleted = add(&site, &ana).await;
    let kept = add(&site, &ana).await;

    let response = delete(&site, &deleted, Some(&ana.cookie)).await;

    assert_sent_to(&response, DELETED);
    assert_eq!(keys_read(&pool, None).await, std::slice::from_ref(&kept));
    assert_eq!(
        keys_read(&pool, Some(&ana.cookie)).await,
        std::slice::from_ref(&kept)
    );
    for cookie in [None, Some(ana.cookie.as_str())] {
        assert_eq!(
            addresses_answer(&site, &deleted, cookie).await,
            [StatusCode::NOT_FOUND; 2]
        );
    }
    assert_eq!(stored_keys(&site).await, objects_of(&kept));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn deleting_an_image_marks_the_problem_edited(pool: PgPool) {
    let ana = ana_and_her_problem(&pool).await;
    let site = Site::new(&pool);
    let key = add(&site, &ana).await;
    sqlx::query("UPDATE problems SET edited_at = NULL")
        .execute(&pool)
        .await
        .unwrap();

    delete(&site, &key, Some(&ana.cookie)).await;

    assert!(edited_at(&pool).await.is_some());
    assert!(read(&pool, None).await["editedAt"].is_string());
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_blocked_poster_deletes_an_image(pool: PgPool) {
    let ana = ana_and_her_problem(&pool).await;
    let site = Site::new(&pool);
    let key = add(&site, &ana).await;
    block(&pool, "Ana").await;

    let response = delete(&site, &key, Some(&ana.cookie)).await;

    assert_sent_to(&response, DELETED);
    assert_eq!(keys_read(&pool, None).await, Vec::<String>::new());
    assert_eq!(stored_keys(&site).await, Vec::<String>::new());
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_poster_of_a_hidden_problem_deletes_an_image(pool: PgPool) {
    let ana = ana_and_her_problem(&pool).await;
    let site = Site::new(&pool);
    let key = add(&site, &ana).await;
    hide_the_first(&pool).await;

    let response = delete(&site, &key, Some(&ana.cookie)).await;

    assert_sent_to(&response, DELETED);
    assert_eq!(
        keys_read(&pool, Some(&ana.cookie)).await,
        Vec::<String>::new()
    );
    assert_eq!(stored_keys(&site).await, Vec::<String>::new());
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn another_member_is_sent_to_the_bare_address_and_the_image_stays(pool: PgPool) {
    let ana = ana_and_her_problem(&pool).await;
    let jose = logged_in_member(&pool, "José").await;
    let site = Site::new(&pool);
    let key = add(&site, &ana).await;

    let response = delete(&site, &key, Some(&jose.cookie)).await;

    assert_sent_to(&response, "/problemas/1");
    assert_eq!(keys_read(&pool, None).await, std::slice::from_ref(&key));
    assert_eq!(stored_keys(&site).await, objects_of(&key));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn nobody_logged_in_is_sent_to_log_in_and_the_image_stays(pool: PgPool) {
    let ana = ana_and_her_problem(&pool).await;
    let site = Site::new(&pool);
    let key = add(&site, &ana).await;

    let response = delete(&site, &key, None).await;

    assert_sent_to(&response, "/entrar?destino=problema-1");
    assert_eq!(keys_read(&pool, None).await, std::slice::from_ref(&key));
    assert_eq!(stored_keys(&site).await, objects_of(&key));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_problem_posted_by_nobody_keeps_its_images(pool: PgPool) {
    let ana = ana_and_her_problem(&pool).await;
    let site = Site::new(&pool);
    let key = add(&site, &ana).await;
    // What leaving the site does to the Problems a Member posted.
    sqlx::query("UPDATE problems SET posted_by = NULL")
        .execute(&pool)
        .await
        .unwrap();

    let response = delete(&site, &key, Some(&ana.cookie)).await;

    assert_sent_to(&response, "/problemas/1");
    assert_eq!(keys_read(&pool, None).await, std::slice::from_ref(&key));
    assert_eq!(stored_keys(&site).await, objects_of(&key));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_second_press_is_sent_to_the_bare_address(pool: PgPool) {
    let ana = ana_and_her_problem(&pool).await;
    let site = Site::new(&pool);
    let key = add(&site, &ana).await;
    delete(&site, &key, Some(&ana.cookie)).await;

    let again = delete(&site, &key, Some(&ana.cookie)).await;

    assert_sent_to(&again, "/problemas/1");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn an_image_of_another_problem_of_the_poster_is_not_deleted_through_this_one(pool: PgPool) {
    let ana = ana_and_her_problem(&pool).await;
    problem_posted_by(&pool, Some(&ana)).await;
    let site = Site::new(&pool);
    let key = add(&site, &ana).await;

    let response = delete_at(&site, "2", &key, Some(&ana.cookie)).await;

    assert_sent_to(&response, "/problemas/2");
    assert_eq!(keys_read(&pool, None).await, std::slice::from_ref(&key));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn an_address_that_names_no_number_or_no_key_is_a_404(pool: PgPool) {
    let ana = ana_and_her_problem(&pool).await;
    let site = Site::new(&pool);
    let key = add(&site, &ana).await;

    for (number, key) in [
        ("01", key.as_str()),
        ("uno", key.as_str()),
        ("1", "0123456789ABCDEF0123456789ABCDEF"),
        ("1", "not-a-key"),
    ] {
        let response = delete_at(&site, number, key, Some(&ana.cookie)).await;
        assert_eq!(response.status, StatusCode::NOT_FOUND, "{number} {key}");
    }
    assert_eq!(keys_read(&pool, None).await, [key]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_deleted_image_still_counts_toward_the_members_day(pool: PgPool) {
    let ana = ana_and_her_problem(&pool).await;
    past_the_first_day(&pool).await;
    // Nine uploads already today.
    sqlx::query(
        "INSERT INTO picture_uploads (kind, member_id, uploaded_at)
         SELECT 'image', $1, now() - interval '1 hour' FROM generate_series(1, 9)",
    )
    .bind(ana.member.id().as_uuid())
    .execute(&pool)
    .await
    .unwrap();
    let site = Site::new(&pool);
    let tenth = add(&site, &ana).await;

    delete(&site, &tenth, Some(&ana.cookie)).await;

    assert_eq!(uploads_logged(&pool).await, 10);
    let eleventh = send_add(&site, &ana).await;
    assert_eq!(eleventh.status, StatusCode::SEE_OTHER);
    assert!(
        eleventh
            .header(header::LOCATION)
            .contains("error=limite-diario"),
        "{}",
        eleventh.header(header::LOCATION)
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn one_more_is_added_in_the_place_of_one_deleted_from_three(pool: PgPool) {
    let ana = ana_and_her_problem(&pool).await;
    // On her first day the fourth upload would meet the first day's cap of three.
    past_the_first_day(&pool).await;
    let site = Site::new(&pool);
    let first = add(&site, &ana).await;
    add(&site, &ana).await;
    add(&site, &ana).await;
    assert_sent_to(
        &send_add(&site, &ana).await,
        "/problemas/1-falta-alumbrado-en-el-parque/foto",
    );

    delete(&site, &first, Some(&ana.cookie)).await;

    assert_sent_to(&send_add(&site, &ana).await, ADDED);
    assert_eq!(keys_read(&pool, None).await.len(), 3);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_store_that_fails_to_delete_does_not_fail_the_deletion(pool: PgPool) {
    let ana = ana_and_her_problem(&pool).await;
    let site = Site::new(&pool);
    let key = add(&site, &ana).await;
    site.images.fail();

    let response = delete(&site, &key, Some(&ana.cookie)).await;

    assert_sent_to(&response, DELETED);
    assert_eq!(keys_read(&pool, None).await, Vec::<String>::new());
    assert_eq!(
        addresses_answer(&site, &key, None).await,
        [StatusCode::NOT_FOUND; 2]
    );
}

// Removing a Problem erases its Images.

/// What `backend problem remove --number 1 --reason personal-data` runs, with `site`'s store.
async fn maintainer_removes_the_first(site: &Site) {
    let problem = ProblemToRemove::read("1", "personal-data").unwrap();
    let store = StoreAdapter::Memory(site.images.clone());
    remove_problem_by_number(&site.pool, &store, &problem)
        .await
        .unwrap();
}

/// Ana's **Problem** numbered 1 with two **Images**, and José's numbered 2 with one, all added
/// through the route. Answers Ana, the keys of her **Images** and the key of José's.
async fn two_problems_with_images(site: &Site) -> (LoggedIn, Vec<String>, String) {
    let ana = ana_and_her_problem(&site.pool).await;
    let jose = logged_in_member(&site.pool, "José").await;
    problem_posted_by(&site.pool, Some(&jose)).await;
    let anas = vec![add(site, &ana).await, add(site, &ana).await];
    let request = from_the_site(Method::POST, "/api/v1/problems/2/images")
        .header(header::CONTENT_TYPE, multipart_type())
        .header(header::COOKIE, &jose.cookie)
        .body(Body::from(image_form("", "foto.webp", &picture(WEBP))))
        .unwrap();
    site.send_from(NODE_PEER, request).await;
    let joses = stored_keys(site)
        .await
        .into_iter()
        .map(|object| object["images/".len().."images/".len() + 32].to_owned())
        .find(|key| !anas.contains(key))
        .unwrap();
    (ana, anas, joses)
}

/// Asserts that the **Images** keyed `gone` answer 404 at both addresses and that the store
/// holds only the objects of the one keyed `kept`.
async fn assert_erased(site: &Site, gone: &[String], kept: &str) {
    for key in gone {
        assert_eq!(
            addresses_answer(site, key, None).await,
            [StatusCode::NOT_FOUND; 2],
            "{key}"
        );
    }
    assert_eq!(stored_keys(site).await, objects_of(kept));
    let rows: i64 = sqlx::query_scalar("SELECT count(*) FROM problem_images")
        .fetch_one(&site.pool)
        .await
        .unwrap();
    assert_eq!(rows, 1);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_poster_removing_a_problem_erases_its_images_at_once(pool: PgPool) {
    let site = Site::new(&pool);
    let (ana, anas, joses) = two_problems_with_images(&site).await;

    let request = from_the_site(Method::POST, "/api/v1/problems/1/remove")
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .header(header::COOKIE, &ana.cookie)
        .body(Body::empty())
        .unwrap();
    let response = site.send_from(NODE_PEER, request).await;

    assert_sent_to(&response, "/?aviso=problema-eliminado");
    assert_erased(&site, &anas, &joses).await;
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_maintainer_removing_a_problem_erases_its_images_at_once(pool: PgPool) {
    let site = Site::new(&pool);
    let (_, anas, joses) = two_problems_with_images(&site).await;

    maintainer_removes_the_first(&site).await;

    assert_erased(&site, &anas, &joses).await;
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_store_that_fails_does_not_fail_a_removal(pool: PgPool) {
    let site = Site::new(&pool);
    let (_, anas, _) = two_problems_with_images(&site).await;
    site.images.fail();

    maintainer_removes_the_first(&site).await;

    for key in &anas {
        assert_eq!(
            addresses_answer(&site, key, None).await,
            [StatusCode::NOT_FOUND; 2],
            "{key}"
        );
    }
    let removed: i64 = sqlx::query_scalar("SELECT count(*) FROM removed_posts")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(removed, 1);
}

// A maintainer's `backend image remove`.

/// What `backend image remove --key <key>` runs, with `site`'s store.
async fn maintainer_removes(site: &Site, key: &str) -> Result<i64, ImageCommandError> {
    let image = ImageToRemove::read(key).unwrap();
    let store = StoreAdapter::Memory(site.images.clone());
    remove_image_by_key(&site.pool, &store, &image).await
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_maintainer_erases_an_image_and_it_is_gone_from_the_read_its_addresses_and_the_store(
    pool: PgPool,
) {
    let ana = ana_and_her_problem(&pool).await;
    let site = Site::new(&pool);
    let erased = add(&site, &ana).await;
    let kept = add(&site, &ana).await;

    let removed = maintainer_removes(&site, &erased).await;

    assert_eq!(removed, Ok(1));
    for cookie in [None, Some(ana.cookie.as_str())] {
        assert_eq!(keys_read(&pool, cookie).await, std::slice::from_ref(&kept));
        assert_eq!(
            addresses_answer(&site, &erased, cookie).await,
            [StatusCode::NOT_FOUND; 2]
        );
    }
    assert_eq!(stored_keys(&site).await, objects_of(&kept));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_maintainer_erasing_an_image_leaves_the_edit_mark_as_it_was(pool: PgPool) {
    let ana = ana_and_her_problem(&pool).await;
    let site = Site::new(&pool);
    let first = add(&site, &ana).await;
    let second = add(&site, &ana).await;
    sqlx::query("UPDATE problems SET edited_at = NULL")
        .execute(&pool)
        .await
        .unwrap();

    maintainer_removes(&site, &first).await.unwrap();

    assert_eq!(edited_at(&pool).await, None);
    assert_eq!(read(&pool, None).await["editedAt"], Value::Null);

    sqlx::query("UPDATE problems SET edited_at = '2026-12-01T10:00:00Z'")
        .execute(&pool)
        .await
        .unwrap();
    let before = edited_at(&pool).await;

    maintainer_removes(&site, &second).await.unwrap();

    assert_eq!(edited_at(&pool).await, before);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_maintainer_erases_an_image_of_a_hidden_problem(pool: PgPool) {
    let ana = ana_and_her_problem(&pool).await;
    let site = Site::new(&pool);
    let key = add(&site, &ana).await;
    hide_the_first(&pool).await;

    let removed = maintainer_removes(&site, &key).await;

    assert_eq!(removed, Ok(1));
    assert_eq!(
        keys_read(&pool, Some(&ana.cookie)).await,
        Vec::<String>::new()
    );
    assert_eq!(
        addresses_answer(&site, &key, Some(&ana.cookie)).await,
        [StatusCode::NOT_FOUND; 2]
    );
    assert_eq!(stored_keys(&site).await, Vec::<String>::new());
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_maintainer_erases_an_image_of_a_problem_posted_by_nobody(pool: PgPool) {
    let ana = ana_and_her_problem(&pool).await;
    let site = Site::new(&pool);
    let key = add(&site, &ana).await;
    // What leaving the site does to the Problems a Member posted.
    sqlx::query("UPDATE problems SET posted_by = NULL")
        .execute(&pool)
        .await
        .unwrap();

    let removed = maintainer_removes(&site, &key).await;

    assert_eq!(removed, Ok(1));
    assert_eq!(keys_read(&pool, None).await, Vec::<String>::new());
    assert_eq!(
        addresses_answer(&site, &key, None).await,
        [StatusCode::NOT_FOUND; 2]
    );
    assert_eq!(stored_keys(&site).await, Vec::<String>::new());
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_maintainer_erases_only_the_image_keyed_and_answers_its_problems_number(pool: PgPool) {
    let site = Site::new(&pool);
    let (_, anas, joses) = two_problems_with_images(&site).await;

    let removed = maintainer_removes(&site, &joses).await;

    assert_eq!(removed, Ok(2));
    assert_eq!(keys_read(&pool, None).await, anas);
    let mut kept = [objects_of(&anas[0]), objects_of(&anas[1])].concat();
    kept.sort();
    assert_eq!(stored_keys(&site).await, kept);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_key_no_image_has_is_refused_and_nothing_changes(pool: PgPool) {
    let ana = ana_and_her_problem(&pool).await;
    let site = Site::new(&pool);
    let key = add(&site, &ana).await;
    maintainer_removes(&site, &key).await.unwrap();
    let kept = add(&site, &ana).await;

    for unknown in [key.as_str(), "0123456789abcdef0123456789abcdef"] {
        let refused = maintainer_removes(&site, unknown).await;

        assert_eq!(refused, Err(ImageCommandError::NoImage), "{unknown}");
    }
    assert_eq!(keys_read(&pool, None).await, std::slice::from_ref(&kept));
    assert_eq!(stored_keys(&site).await, objects_of(&kept));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_store_that_fails_does_not_fail_a_maintainers_erasure(pool: PgPool) {
    let ana = ana_and_her_problem(&pool).await;
    let site = Site::new(&pool);
    let key = add(&site, &ana).await;
    site.images.fail();

    let removed = maintainer_removes(&site, &key).await;

    assert_eq!(removed, Ok(1));
    assert_eq!(keys_read(&pool, None).await, Vec::<String>::new());
}
