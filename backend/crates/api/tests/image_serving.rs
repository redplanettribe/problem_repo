//! The addresses a browser fetches an **Image** from, on a freshly migrated Postgres per test
//! with the memory store: what they answer, with which headers, and to whom.
//!
//! What a store that lacks an object leaves in the logs is in `image_serving_logging.rs`.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use api::{
    ProblemToHide, StoreAdapter, hide_problem_by_number, problem_number_given,
    unhide_problem_by_number,
};
use axum::body::Body;
use axum::http::{Method, StatusCode, header};
use domain::images::application::ObjectStore;
use sqlx::PgPool;

use common::{
    LoggedIn, NODE_PEER, Site, TestResponse, from_the_site, image_form, logged_in_member,
    multipart_type, picture, send,
};

/// The two sizes an **Image** is kept at, as their addresses end.
const SIZES: [&str; 2] = ["1600", "400"];

/// Ana, logged in, and the **Problem** numbered 1, posted by her, with one **Image** she added
/// through the upload route; and the **Image's** key.
async fn ana_and_her_image(site: &Site) -> (LoggedIn, String) {
    let ana = logged_in_member(&site.pool, "Ana").await;
    sqlx::query(
        "INSERT INTO problems (title, description, posted_by)
         VALUES ('Falta alumbrado en el parque', 'Desde marzo no hay luz.', $1)",
    )
    .bind(ana.member.id().as_uuid())
    .execute(&site.pool)
    .await
    .unwrap();
    let request = from_the_site(Method::POST, "/api/v1/problems/1/images")
        .header(header::CONTENT_TYPE, multipart_type())
        .header(header::COOKIE, &ana.cookie)
        .body(Body::from(image_form(
            "",
            "foto.jpg",
            &picture("sideways-with-gps.jpg"),
        )))
        .unwrap();
    let response = site.send_from(NODE_PEER, request).await;
    assert_eq!(response.status, StatusCode::SEE_OTHER);
    let key: String = sqlx::query_scalar("SELECT key FROM problem_images")
        .fetch_one(&site.pool)
        .await
        .unwrap();
    (ana, key)
}

/// The address of the version of the **Image** `key` kept at `size` pixels.
fn address(key: &str, size: &str) -> String {
    format!("/api/v1/images/{key}/{size}.jpg")
}

/// `cookie`'s Member, or nobody, fetches the **Image** `key` at `size`.
async fn fetch(site: &Site, key: &str, size: &str, cookie: Option<&str>) -> TestResponse {
    fetch_holding(site, key, size, cookie, None).await
}

/// `cookie`'s Member, or nobody, fetches the **Image** `key` at `size` again, holding a copy
/// whose entity tag is `etag`.
async fn fetch_again(
    site: &Site,
    key: &str,
    size: &str,
    cookie: Option<&str>,
    etag: &str,
) -> TestResponse {
    fetch_holding(site, key, size, cookie, Some(etag)).await
}

/// `cookie`'s Member, or nobody, fetches the **Image** `key` at `size`, with `etag` as its
/// `If-None-Match` when there is one.
async fn fetch_holding(
    site: &Site,
    key: &str,
    size: &str,
    cookie: Option<&str>,
    etag: Option<&str>,
) -> TestResponse {
    let mut request = from_the_site(Method::GET, &address(key, size));
    if let Some(etag) = etag {
        request = request.header(header::IF_NONE_MATCH, etag);
    }
    if let Some(cookie) = cookie {
        request = request.header(header::COOKIE, cookie);
    }
    site.send_from(NODE_PEER, request.body(Body::empty()).unwrap())
        .await
}

/// The object the version of `key` at `size` is kept under.
fn object(key: &str, size: &str) -> String {
    format!("images/{key}/{size}.jpg")
}

/// What `site`'s store holds under `object`.
async fn stored(site: &Site, object: &str) -> Option<Vec<u8>> {
    StoreAdapter::Memory(site.images.clone())
        .get(object)
        .await
        .unwrap()
}

/// Empties `site`'s store of both versions of `key`, as a store that lost them would be.
async fn lose_the_objects(site: &Site, key: &str) {
    let store = StoreAdapter::Memory(site.images.clone());
    for size in SIZES {
        store.delete(&object(key, size)).await.unwrap();
    }
}

/// What `backend problem hide --number 1 --reason personal-data` runs.
async fn hide_the_first(pool: &PgPool) {
    let problem = ProblemToHide::read("1", "personal-data", None).unwrap();
    hide_problem_by_number(pool, &problem).await.unwrap();
}

/// What `backend problem unhide --number 1` runs.
async fn unhide_the_first(pool: &PgPool) {
    unhide_problem_by_number(pool, problem_number_given("1").unwrap())
        .await
        .unwrap();
}

/// Asserts that `response` carries the headers every answer with a picture carries, with
/// `etag` as its entity tag.
fn assert_picture_headers(response: &TestResponse, etag: &str) {
    assert_eq!(response.header(header::CONTENT_TYPE), "image/jpeg");
    assert_eq!(response.header(header::X_CONTENT_TYPE_OPTIONS), "nosniff");
    assert_eq!(
        response.header(header::CONTENT_SECURITY_POLICY),
        "default-src 'none'; sandbox"
    );
    assert_eq!(response.header(header::CACHE_CONTROL), "private, no-cache");
    assert_eq!(response.header(header::ETAG), etag);
}

/// Asserts that `response` is the 404 an address that never held a picture answers.
async fn assert_not_found(site: &Site, response: &TestResponse) {
    let never = fetch(site, &"0".repeat(32), "1600", None).await;
    assert_eq!(response.status, StatusCode::NOT_FOUND);
    for name in [header::CONTENT_TYPE, header::ETAG, header::CACHE_CONTROL] {
        assert_eq!(
            response.headers.get(&name),
            never.headers.get(&name),
            "{name}"
        );
    }
    assert_eq!(response.bytes, never.bytes);
}

/// Asserts that `response` is a `200` with the bytes kept of `key` at `size`.
async fn assert_served(site: &Site, response: &TestResponse, key: &str, size: &str) {
    assert_eq!(response.status, StatusCode::OK);
    let kept = stored(site, &object(key, size)).await.unwrap();
    assert_eq!(response.bytes, kept);
}

// What an address answers.

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn an_images_two_addresses_answer_its_kept_jpegs_with_the_headers_of_a_picture(pool: PgPool) {
    let site = Site::new(&pool);
    let (_, key) = ana_and_her_image(&site).await;

    for size in SIZES {
        let response = fetch(&site, &key, size, None).await;

        assert_served(&site, &response, &key, size).await;
        assert_picture_headers(&response, &format!("\"{key}-{size}\""));
    }
    let large = fetch(&site, &key, "1600", None).await.bytes;
    let small = fetch(&site, &key, "400", None).await.bytes;
    assert_ne!(large, small);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_copy_whose_tag_matches_is_answered_304_without_asking_the_store(pool: PgPool) {
    let site = Site::new(&pool);
    let (_, key) = ana_and_her_image(&site).await;
    let etags = [
        fetch(&site, &key, "1600", None)
            .await
            .header(header::ETAG)
            .to_owned(),
        fetch(&site, &key, "400", None)
            .await
            .header(header::ETAG)
            .to_owned(),
    ];
    // Asked, a store that lost them would answer the site's failure.
    lose_the_objects(&site, &key).await;

    for (size, etag) in SIZES.into_iter().zip(&etags) {
        for held in [
            etag.clone(),
            format!("\"other\", {etag}"),
            format!("W/{etag}"),
        ] {
            let response = fetch_again(&site, &key, size, None, &held).await;

            assert_eq!(response.status, StatusCode::NOT_MODIFIED, "{held}");
            assert!(response.bytes.is_empty());
            assert_picture_headers(&response, etag);
        }
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_copy_whose_tag_does_not_match_is_sent_the_bytes(pool: PgPool) {
    let site = Site::new(&pool);
    let (_, key) = ana_and_her_image(&site).await;
    // The tag of the other size of the same Image.
    let held = format!("\"{key}-400\"");

    let response = fetch_again(&site, &key, "1600", None, &held).await;

    assert_served(&site, &response, &key, "1600").await;
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_key_no_image_has_answers_404(pool: PgPool) {
    let site = Site::new(&pool);
    let (_, key) = ana_and_her_image(&site).await;

    let unknown = fetch(&site, &"f".repeat(32), "1600", None).await;
    assert_eq!(unknown.status, StatusCode::NOT_FOUND);
    for not_a_key in [key.to_uppercase(), key[1..].to_owned(), format!("{key}0")] {
        let response = fetch(&site, &not_a_key, "1600", None).await;
        assert_not_found(&site, &response).await;
    }
    let other_size = fetch(&site, &key, "800", None).await;
    assert_not_found(&site, &other_size).await;
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_row_whose_object_is_missing_answers_503(pool: PgPool) {
    let site = Site::new(&pool);
    let (_, key) = ana_and_her_image(&site).await;
    lose_the_objects(&site, &key).await;

    for size in SIZES {
        let response = fetch(&site, &key, size, None).await;

        assert_eq!(response.status, StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(
            response.header(header::CONTENT_TYPE),
            "application/problem+json"
        );
        assert_eq!(
            response.body["detail"],
            "The server could not complete the request."
        );
    }
}

// Who sees what.

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn an_image_of_a_hidden_problem_answers_404_to_all_but_its_poster(pool: PgPool) {
    let site = Site::new(&pool);
    let (ana, key) = ana_and_her_image(&site).await;
    let bea = logged_in_member(&pool, "Bea").await;
    hide_the_first(&pool).await;

    for size in SIZES {
        for cookie in [None, Some(bea.cookie.as_str())] {
            let response = fetch(&site, &key, size, cookie).await;
            assert_not_found(&site, &response).await;
        }
        let posters = fetch(&site, &key, size, Some(&ana.cookie)).await;
        assert_served(&site, &posters, &key, size).await;
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn an_image_of_a_problem_shown_again_answers_200_to_all(pool: PgPool) {
    let site = Site::new(&pool);
    let (ana, key) = ana_and_her_image(&site).await;
    let bea = logged_in_member(&pool, "Bea").await;
    hide_the_first(&pool).await;
    unhide_the_first(&pool).await;

    for size in SIZES {
        for cookie in [None, Some(bea.cookie.as_str()), Some(ana.cookie.as_str())] {
            let response = fetch(&site, &key, size, cookie).await;
            assert_served(&site, &response, &key, size).await;
        }
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_copy_of_an_image_of_a_hidden_problem_is_not_confirmed_to_anyone_but_its_poster(
    pool: PgPool,
) {
    let site = Site::new(&pool);
    let (ana, key) = ana_and_her_image(&site).await;
    let bea = logged_in_member(&pool, "Bea").await;
    let etag = fetch(&site, &key, "1600", None)
        .await
        .header(header::ETAG)
        .to_owned();
    hide_the_first(&pool).await;

    for cookie in [None, Some(bea.cookie.as_str())] {
        let response = fetch_again(&site, &key, "1600", cookie, &etag).await;
        assert_not_found(&site, &response).await;
    }
    let posters = fetch_again(&site, &key, "1600", Some(&ana.cookie), &etag).await;
    assert_eq!(posters.status, StatusCode::NOT_MODIFIED);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn an_image_still_answers_200_after_its_poster_leaves_the_site(pool: PgPool) {
    let site = Site::new(&pool);
    let (ana, key) = ana_and_her_image(&site).await;

    let left = send(&pool, Method::POST, "/api/v1/me/leave", Some(&ana.cookie)).await;
    assert_eq!(left.status, StatusCode::SEE_OTHER);

    for size in SIZES {
        let response = fetch(&site, &key, size, None).await;
        assert_served(&site, &response, &key, size).await;
    }
}
