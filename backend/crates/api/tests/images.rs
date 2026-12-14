//! A **Member** adding an **Image** to a **Problem** they posted, on a freshly migrated Postgres
//! per test with the memory store: the upload route, where each outcome sends the browser, what
//! the store then holds, and what the read of the **Problem** shows.
//!
//! What an upload leaves in the logs is in `image_logging.rs`.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use api::{
    EmailToOperator, MemberToBlock, ProblemToHide, StoreAdapter, block_by_username,
    hide_problem_by_number,
};
use axum::body::{Body, Bytes};
use axum::http::{Method, Request, StatusCode, header};
use domain::images::application::ObjectStore;
use http_body_util::{BodyExt, Channel};
use serde_json::Value;
use sqlx::PgPool;

use common::{
    LoggedIn, NODE_PEER, Site, TestResponse, from_the_site, image_form, image_form_up_to_the_file,
    logged_in_member, multipart_type, picture, send,
};

/// The title of the **Problem** each test adds to, numbered 1.
const TITLE: &str = "Falta alumbrado en el parque";

/// Its page, by the slug of [`TITLE`].
const PAGE: &str = "/problemas/1-falta-alumbrado-en-el-parque";

/// Where the browser is sent once an **Image** is added.
const ADDED: &str = "/problemas/1-falta-alumbrado-en-el-parque?aviso=foto-agregada";

/// The form that adds an **Image** to it.
const FORM_PAGE: &str = "/problemas/1-falta-alumbrado-en-el-parque/foto";

/// A JPEG, upright 1000 by 2000, with a GPS position.
const JPEG: &str = "sideways-with-gps.jpg";

/// Ana, logged in, and the **Problem** numbered 1, titled [`TITLE`], posted by her an hour ago.
async fn ana_and_her_problem(pool: &PgPool) -> LoggedIn {
    let ana = logged_in_member(pool, "Ana").await;
    sqlx::query(
        "INSERT INTO problems (title, description, posted_by, created_at, updated_at)
         VALUES ($1, 'Desde marzo no hay luz.', $2, now() - interval '1 hour',
                 now() - interval '1 hour')",
    )
    .bind(TITLE)
    .bind(ana.member.id().as_uuid())
    .execute(pool)
    .await
    .unwrap();
    ana
}

/// A browser on the site sending the form that adds an **Image** to the **Problem** at
/// `number`, with `body`, as `cookie`'s Member, or as nobody.
fn uploading(number: &str, body: Body, cookie: Option<&str>) -> Request<Body> {
    let mut request = from_the_site(Method::POST, &format!("/api/v1/problems/{number}/images"))
        .header(header::CONTENT_TYPE, multipart_type());
    if let Some(cookie) = cookie {
        request = request.header(header::COOKIE, cookie);
    }
    request.body(body).unwrap()
}

/// `cookie`'s Member, or nobody, sends `body` to the **Problem** numbered 1 of `site`.
async fn upload(site: &Site, cookie: Option<&str>, body: Vec<u8>) -> TestResponse {
    let request = uploading("1", Body::from(body), cookie);
    site.send_from(NODE_PEER, request).await
}

/// `member` adds `file`, described as `description`, to the **Problem** numbered 1 of `site`.
async fn add(site: &Site, member: &LoggedIn, description: &str, file: &[u8]) -> TestResponse {
    upload(
        site,
        Some(&member.cookie),
        image_form(description, "foto.jpg", file),
    )
    .await
}

/// The **Problem** numbered 1 as `cookie`'s Member, or nobody, reads it.
async fn read(pool: &PgPool, cookie: Option<&str>) -> Value {
    let response = send(pool, Method::GET, "/api/v1/problems/1", cookie).await;
    assert_eq!(response.status, StatusCode::OK);
    response.body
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

/// The bytes `site`'s store holds under `key`.
async fn stored(site: &Site, key: &str) -> Option<Vec<u8>> {
    StoreAdapter::Memory(site.images.clone())
        .get(key)
        .await
        .unwrap()
}

/// How many **Images** and how many logged uploads the database holds.
async fn rows(pool: &PgPool) -> (i64, i64) {
    sqlx::query_as(
        "SELECT (SELECT count(*) FROM problem_images), (SELECT count(*) FROM picture_uploads)",
    )
    .fetch_one(pool)
    .await
    .unwrap()
}

/// Asserts that `response` sends the browser to `location`.
fn assert_sent_to(response: &TestResponse, location: &str) {
    assert_eq!(response.status, StatusCode::SEE_OTHER);
    assert_eq!(response.header(header::LOCATION), location);
}

/// Asserts that nothing of an upload was kept: no object, no row and no logged upload.
async fn assert_nothing_kept(site: &Site) {
    assert_eq!(stored_keys(site).await, Vec::<String>::new());
    assert_eq!(rows(&site.pool).await, (0, 0));
}

/// Stores `count` **Images** on the **Problem** numbered 1, with keys of their own and no
/// objects, as if added before.
async fn images_already_there(pool: &PgPool, count: u8) {
    for seed in 0..count {
        sqlx::query(
            "INSERT INTO problem_images (key, problem_id, width, height, added_at)
             SELECT $1, id, 1600, 1200, now() - interval '1 hour' FROM problems WHERE number = 1",
        )
        .bind(format!("{seed:032x}"))
        .execute(pool)
        .await
        .unwrap();
    }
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

/// Moves every **Member's** consent to the **Privacy notice** before the one in force.
async fn consent_to_the_older_notice(pool: &PgPool) {
    sqlx::query("UPDATE members SET consent_version = $1")
        .bind(i64::from(api::CONSENT_VERSION) - 1)
        .execute(pool)
        .await
        .unwrap();
}

/// Ends `member`'s first day, by moving when they consented two days into the past.
async fn end_first_day_of(pool: &PgPool, member: &LoggedIn) {
    sqlx::query("UPDATE members SET consented_at = consented_at - interval '2 days' WHERE id = $1")
        .bind(member.member.id().as_uuid())
        .execute(pool)
        .await
        .unwrap();
}

/// Logs `count` uploads of `kind` (`image` or `avatar`) by `member`, or by **Members** who
/// left, `ago` (Postgres syntax) before now, as the caps count them.
async fn uploads_logged(
    pool: &PgPool,
    member: Option<&LoggedIn>,
    kind: &str,
    count: i32,
    ago: &str,
) {
    sqlx::query(
        "INSERT INTO picture_uploads (kind, member_id, uploaded_at)
         SELECT $1, $2, now() - $4::interval FROM generate_series(1, $3)",
    )
    .bind(kind)
    .bind(member.map(|member| member.member.id().as_uuid()))
    .bind(count)
    .bind(ago)
    .execute(pool)
    .await
    .unwrap();
}

/// Fills the site's hourly upload cap but one, with uploads of **Images** and **Avatars** by
/// **Members** who left, 30 minutes ago.
async fn site_uploads_but_one(pool: &PgPool) {
    uploads_logged(pool, None, "image", 60, "30 minutes").await;
    uploads_logged(pool, None, "avatar", 39, "30 minutes").await;
}

/// The email that tells the Operator an upload filled the site's hourly cap.
fn hourly_upload_cap_filled() -> EmailToOperator {
    EmailToOperator {
        from: "avisos@login.example.test".to_owned(),
        to: "operador@example.test".to_owned(),
        subject: "El sitio llegó a su límite de fotos".to_owned(),
        body: "AVISO: el sitio llegó a su límite de 100 fotos subidas en una hora, contando las \
               fotos de los problemas y las fotos de perfil. Nadie puede subir otra foto hasta \
               que pase ese plazo; publicar, leer y reportar siguen abiertos.\n\
               \n\
               Si es un abuso, puedes bloquear a un Miembro con `backend member block`.\n"
            .to_owned(),
        reply_to: None,
    }
}

// Adding.

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn each_of_the_three_formats_is_added_and_kept_twice_under_the_key_the_read_names(
    pool: PgPool,
) {
    let ana = ana_and_her_problem(&pool).await;
    let site = Site::new(&pool);
    // Each file and the size its 1600 px version is kept at: upright, scaled down, or as it is.
    let files = [
        (JPEG, 800, 1600),
        ("transparent.png", 1600, 533),
        ("small.webp", 300, 200),
    ];

    for (file, _, _) in files {
        let response = add(&site, &ana, "", &picture(file)).await;
        assert_sent_to(&response, ADDED);
    }

    let images = read(&pool, Some(&ana.cookie)).await["images"].clone();
    let images = images.as_array().unwrap();
    assert_eq!(images.len(), files.len());
    let mut expected_keys = Vec::new();
    for (image, (file, width, height)) in images.iter().zip(files) {
        assert_eq!(
            (image["width"].as_i64(), image["height"].as_i64()),
            (Some(width), Some(height)),
            "{file}"
        );
        let key = image["key"].as_str().unwrap();
        assert_eq!(key.len(), 32, "{file}");
        for version in ["1600.jpg", "400.jpg"] {
            let object = format!("images/{key}/{version}");
            let bytes = stored(&site, &object)
                .await
                .unwrap_or_else(|| panic!("{object}"));
            assert_eq!(bytes[..2], [0xFF, 0xD8], "{object} is no JPEG");
            expected_keys.push(object);
        }
    }
    expected_keys.sort();
    assert_eq!(stored_keys(&site).await, expected_keys);
    assert_eq!(rows(&pool).await, (3, 3));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_read_lists_the_images_in_upload_order_with_the_description_or_none(pool: PgPool) {
    let ana = ana_and_her_problem(&pool).await;
    let site = Site::new(&pool);

    add(&site, &ana, "  La esquina\r\nsin luz ", &picture(JPEG)).await;
    add(&site, &ana, "", &picture("small.webp")).await;
    add(&site, &ana, " \t ", &picture("transparent.png")).await;

    let problem = read(&pool, None).await;
    let descriptions: Vec<&Value> = problem["images"]
        .as_array()
        .unwrap()
        .iter()
        .map(|image| &image["description"])
        .collect();
    assert_eq!(
        descriptions,
        [
            &Value::from("La esquina sin luz"),
            &Value::Null,
            &Value::Null
        ]
    );
    let widths: Vec<i64> = problem["images"]
        .as_array()
        .unwrap()
        .iter()
        .map(|image| image["width"].as_i64().unwrap())
        .collect();
    assert_eq!(widths, [800, 300, 1600]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn images_of_the_same_moment_are_read_in_the_order_of_their_keys(pool: PgPool) {
    ana_and_her_problem(&pool).await;
    for key in ["b".repeat(32), "a".repeat(32)] {
        sqlx::query(
            "INSERT INTO problem_images (key, problem_id, width, height, added_at)
             SELECT $1, id, 1600, 1200, '2026-12-13T12:00:00Z' FROM problems",
        )
        .bind(key)
        .execute(&pool)
        .await
        .unwrap();
    }

    let problem = read(&pool, None).await;

    let keys: Vec<&str> = problem["images"]
        .as_array()
        .unwrap()
        .iter()
        .map(|image| image["key"].as_str().unwrap())
        .collect();
    assert_eq!(keys, ["a".repeat(32), "b".repeat(32)]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_list_and_the_search_carry_nothing_of_the_images(pool: PgPool) {
    let ana = ana_and_her_problem(&pool).await;
    add(&Site::new(&pool), &ana, "La esquina", &picture(JPEG)).await;

    for uri in ["/api/v1/problems", "/api/v1/problems/search?q=alumbrado"] {
        let response = send(&pool, Method::GET, uri, Some(&ana.cookie)).await;

        let item = response.body["items"][0].as_object().unwrap();
        let mut fields: Vec<&str> = item.keys().map(String::as_str).collect();
        fields.sort_unstable();
        assert_eq!(
            fields,
            [
                "createdAt",
                "excerpt",
                "id",
                "number",
                "place",
                "postedBy",
                "slug",
                "title",
                "updatedAt",
                "votedByMe",
                "votes",
            ],
            "{uri}"
        );
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn adding_an_image_marks_the_problem_edited(pool: PgPool) {
    let ana = ana_and_her_problem(&pool).await;
    let before = read(&pool, None).await;
    assert_eq!(before["editedAt"], Value::Null);

    add(&Site::new(&pool), &ana, "", &picture(JPEG)).await;

    let after = read(&pool, None).await;
    assert!(after["editedAt"].is_string());
    assert_eq!(after["updatedAt"], after["editedAt"]);
    assert_ne!(after["updatedAt"], before["updatedAt"]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_posters_read_says_one_more_may_be_added_until_there_are_three(pool: PgPool) {
    let ana = ana_and_her_problem(&pool).await;
    let site = Site::new(&pool);

    for _ in 0..3 {
        let problem = read(&pool, Some(&ana.cookie)).await;
        assert_eq!(
            problem["imageAdding"],
            serde_json::json!({ "refusal": null, "wait": null })
        );
        add(&site, &ana, "", &picture("small.webp")).await;
    }

    let problem = read(&pool, Some(&ana.cookie)).await;
    assert_eq!(
        problem["imageAdding"],
        serde_json::json!({ "refusal": "three", "wait": null })
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_posters_read_of_a_hidden_problem_says_it_takes_no_image(pool: PgPool) {
    let ana = ana_and_her_problem(&pool).await;
    hide_the_first(&pool).await;

    let problem = read(&pool, Some(&ana.cookie)).await;

    assert_eq!(
        problem["imageAdding"],
        serde_json::json!({ "refusal": "hidden", "wait": null })
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn nobody_but_the_poster_is_told_whether_one_more_may_be_added(pool: PgPool) {
    ana_and_her_problem(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;

    for cookie in [None, Some(beto.cookie.as_str())] {
        let problem = read(&pool, cookie).await;
        assert_eq!(problem["imageAdding"], Value::Null);
        assert_eq!(problem["images"], serde_json::json!([]));
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn two_uploads_at_once_to_a_problem_with_two_images_leave_three(pool: PgPool) {
    let ana = ana_and_her_problem(&pool).await;
    images_already_there(&pool, 2).await;
    let site = Site::new(&pool);
    let file = picture("small.webp");

    let (first, second) = tokio::join!(add(&site, &ana, "", &file), add(&site, &ana, "", &file));

    let mut locations = [
        first.header(header::LOCATION).to_owned(),
        second.header(header::LOCATION).to_owned(),
    ];
    locations.sort();
    assert_eq!(locations, [FORM_PAGE, ADDED]);
    assert_eq!(rows(&pool).await, (3, 1));
    // Only the Image added keeps its objects; the two before had none in this test.
    assert_eq!(stored_keys(&site).await.len(), 2);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn an_upload_waits_for_the_problems_lock_and_counts_the_image_added_meanwhile(pool: PgPool) {
    let ana = ana_and_her_problem(&pool).await;
    images_already_there(&pool, 2).await;
    // Another upload holds the Problem's row and has added the third Image, not yet committed.
    let mut other_upload = pool.begin().await.unwrap();
    sqlx::query("SELECT 1 FROM problems WHERE number = 1 FOR UPDATE")
        .execute(&mut *other_upload)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO problem_images (key, problem_id, width, height, added_at)
         SELECT $1, id, 1600, 1200, now() FROM problems WHERE number = 1",
    )
    .bind("f".repeat(32))
    .execute(&mut *other_upload)
    .await
    .unwrap();
    let site = Site::new(&pool);
    let file = picture("small.webp");

    let commit_once_the_upload_waits = async {
        for _ in 0..100 {
            let waiting: i64 = sqlx::query_scalar(
                "SELECT count(*) FROM pg_stat_activity
                 WHERE datname = current_database() AND wait_event_type = 'Lock'",
            )
            .fetch_one(&pool)
            .await
            .unwrap();
            if waiting > 0 {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
        other_upload.commit().await.unwrap();
    };
    let (response, ()) = tokio::join!(add(&site, &ana, "", &file), commit_once_the_upload_waits);

    assert_sent_to(&response, FORM_PAGE);
    assert_eq!(rows(&pool).await, (3, 0));
    assert_eq!(stored_keys(&site).await, Vec::<String>::new());
}

// Caps.

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_tenth_image_of_a_day_is_added_and_an_eleventh_is_sent_back_with_the_wait(pool: PgPool) {
    let ana = ana_and_her_problem(&pool).await;
    end_first_day_of(&pool, &ana).await;
    uploads_logged(&pool, Some(&ana), "image", 9, "2 hours").await;
    let site = Site::new(&pool);

    let tenth = add(&site, &ana, "", &picture("small.webp")).await;

    assert_sent_to(&tenth, ADDED);
    let kept = stored_keys(&site).await;
    assert_eq!(kept.len(), 2);

    let eleventh = add(&site, &ana, "", &picture("small.webp")).await;

    // The nine logged two hours ago leave the day in 22 hours.
    assert_sent_to(
        &eleventh,
        &format!("{FORM_PAGE}?error=limite-diario&horas=22"),
    );
    assert_eq!(stored_keys(&site).await, kept);
    assert_eq!(rows(&pool).await, (1, 10));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn an_upload_waits_for_the_members_lock_and_counts_their_upload_logged_meanwhile(
    pool: PgPool,
) {
    let ana = ana_and_her_problem(&pool).await;
    end_first_day_of(&pool, &ana).await;
    uploads_logged(&pool, Some(&ana), "image", 9, "2 hours").await;
    // Another upload of hers, to another Problem, holds her row and has logged her tenth, not
    // yet committed.
    let mut other_upload = pool.begin().await.unwrap();
    sqlx::query("SELECT 1 FROM members WHERE id = $1 FOR UPDATE")
        .bind(ana.member.id().as_uuid())
        .execute(&mut *other_upload)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO picture_uploads (kind, member_id, uploaded_at) VALUES ('image', $1, now())",
    )
    .bind(ana.member.id().as_uuid())
    .execute(&mut *other_upload)
    .await
    .unwrap();
    let site = Site::new(&pool);
    let file = picture("small.webp");

    let commit_once_the_upload_waits = async {
        for _ in 0..100 {
            let waiting: i64 = sqlx::query_scalar(
                "SELECT count(*) FROM pg_stat_activity
                 WHERE datname = current_database() AND wait_event_type = 'Lock'",
            )
            .fetch_one(&pool)
            .await
            .unwrap();
            if waiting > 0 {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
        other_upload.commit().await.unwrap();
    };
    let (response, ()) = tokio::join!(add(&site, &ana, "", &file), commit_once_the_upload_waits);

    assert_sent_to(
        &response,
        &format!("{FORM_PAGE}?error=limite-diario&horas=22"),
    );
    assert_eq!(rows(&pool).await, (0, 10));
    assert_eq!(stored_keys(&site).await, Vec::<String>::new());
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn on_the_first_day_a_third_image_is_added_and_a_fourth_is_sent_back(pool: PgPool) {
    let ana = ana_and_her_problem(&pool).await;
    uploads_logged(&pool, Some(&ana), "image", 2, "1 hour").await;
    let site = Site::new(&pool);

    let third = add(&site, &ana, "", &picture("small.webp")).await;
    let fourth = add(&site, &ana, "", &picture("small.webp")).await;

    assert_sent_to(&third, ADDED);
    // The two logged an hour ago leave the day in 23 hours, before her first day ends.
    assert_sent_to(
        &fourth,
        &format!("{FORM_PAGE}?error=limite-primer-dia&horas=23"),
    );
    assert_eq!(stored_keys(&site).await.len(), 2);
    assert_eq!(rows(&pool).await, (1, 3));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn past_the_first_day_a_fourth_image_of_the_day_is_added(pool: PgPool) {
    let ana = ana_and_her_problem(&pool).await;
    end_first_day_of(&pool, &ana).await;
    uploads_logged(&pool, Some(&ana), "image", 3, "1 hour").await;
    let site = Site::new(&pool);

    let fourth = add(&site, &ana, "", &picture("small.webp")).await;

    assert_sent_to(&fourth, ADDED);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_members_avatar_changes_do_not_count_toward_their_images(pool: PgPool) {
    let ana = ana_and_her_problem(&pool).await;
    end_first_day_of(&pool, &ana).await;
    uploads_logged(&pool, Some(&ana), "avatar", 10, "1 hour").await;
    let site = Site::new(&pool);

    let response = add(&site, &ana, "", &picture("small.webp")).await;

    assert_sent_to(&response, ADDED);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn an_unreadable_or_too_heavy_file_does_not_count_toward_the_day(pool: PgPool) {
    let ana = ana_and_her_problem(&pool).await;
    end_first_day_of(&pool, &ana).await;
    uploads_logged(&pool, Some(&ana), "image", 9, "2 hours").await;
    let site = Site::new(&pool);
    let mut heavy = picture(JPEG);
    heavy.resize(8_000_001, 0);

    let unreadable = add(&site, &ana, "", &picture("not-a-picture.jpg")).await;
    let too_heavy = add(&site, &ana, "", &heavy).await;
    let tenth = add(&site, &ana, "", &picture("small.webp")).await;

    assert_sent_to(&unreadable, &format!("{FORM_PAGE}?error=ilegible"));
    assert_sent_to(&too_heavy, &format!("{FORM_PAGE}?error=pesada"));
    assert_sent_to(&tenth, ADDED);
    assert_eq!(rows(&pool).await, (1, 10));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_upload_that_fills_the_sites_cap_is_added_and_tells_the_operator_and_the_next_is_sent_back(
    pool: PgPool,
) {
    let ana = ana_and_her_problem(&pool).await;
    site_uploads_but_one(&pool).await;
    let site = Site::new(&pool);

    let hundredth = add(&site, &ana, "", &picture("small.webp")).await;
    let next = add(&site, &ana, "", &picture("small.webp")).await;

    assert_sent_to(&hundredth, ADDED);
    assert_sent_to(&next, &format!("{FORM_PAGE}?error=limite-sitio"));
    assert_eq!(stored_keys(&site).await.len(), 2);
    assert_eq!(rows(&pool).await, (1, 100));
    assert_eq!(site.emails.sent_to_operator(), [hourly_upload_cap_filled()]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn an_email_to_the_operator_that_fails_leaves_the_image_added(pool: PgPool) {
    let ana = ana_and_her_problem(&pool).await;
    site_uploads_but_one(&pool).await;
    let site = Site::new(&pool);
    site.emails.refuse_emails_to_operator();

    let hundredth = add(&site, &ana, "", &picture("small.webp")).await;

    assert_sent_to(&hundredth, ADDED);
    assert_eq!(rows(&pool).await, (1, 100));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn with_the_sites_upload_cap_filled_a_problem_is_still_posted(pool: PgPool) {
    let ana = ana_and_her_problem(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;
    uploads_logged(&pool, None, "image", 300, "3 hours").await;
    let site = Site::new(&pool);

    let refused = add(&site, &ana, "", &picture("small.webp")).await;
    let posting = from_the_site(Method::POST, "/api/v1/problems")
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .header(header::COOKIE, &beto.cookie)
        .body(Body::from("title=Un+bache&description=En+la+esquina."))
        .unwrap();
    let posted = site.send_from(NODE_PEER, posting).await;

    assert_sent_to(&refused, &format!("{FORM_PAGE}?error=limite-sitio"));
    assert_sent_to(&posted, "/problemas/2-un-bache?aviso=publicado");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_posters_read_says_the_daily_cap_is_reached_with_the_wait(pool: PgPool) {
    let ana = ana_and_her_problem(&pool).await;
    end_first_day_of(&pool, &ana).await;
    uploads_logged(&pool, Some(&ana), "image", 10, "2 hours").await;

    let problem = read(&pool, Some(&ana.cookie)).await;

    assert_eq!(
        problem["imageAdding"],
        serde_json::json!({ "refusal": "perDay", "wait": { "hours": 22 } })
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_posters_read_says_the_first_days_cap_is_reached_with_the_wait(pool: PgPool) {
    let ana = ana_and_her_problem(&pool).await;
    uploads_logged(&pool, Some(&ana), "image", 3, "1 hour").await;

    let problem = read(&pool, Some(&ana.cookie)).await;

    assert_eq!(
        problem["imageAdding"],
        serde_json::json!({ "refusal": "firstDay", "wait": { "hours": 23 } })
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_posters_read_says_the_sites_cap_is_reached_over_their_own(pool: PgPool) {
    let ana = ana_and_her_problem(&pool).await;
    // Her own three count across the site too.
    uploads_logged(&pool, Some(&ana), "image", 3, "30 minutes").await;
    uploads_logged(&pool, None, "avatar", 97, "30 minutes").await;

    let problem = read(&pool, Some(&ana.cookie)).await;

    assert_eq!(
        problem["imageAdding"],
        serde_json::json!({ "refusal": "siteWide", "wait": { "minutes": 30 } })
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_posters_read_says_three_before_any_cap(pool: PgPool) {
    let ana = ana_and_her_problem(&pool).await;
    images_already_there(&pool, 3).await;
    uploads_logged(&pool, None, "image", 300, "3 hours").await;

    let problem = read(&pool, Some(&ana.cookie)).await;

    assert_eq!(
        problem["imageAdding"],
        serde_json::json!({ "refusal": "three", "wait": null })
    );
}

// Refusals, where each sends the browser, and that nothing is kept.

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn nobody_logged_in_is_sent_to_log_in_and_back_to_the_problem(pool: PgPool) {
    ana_and_her_problem(&pool).await;
    let site = Site::new(&pool);

    let response = upload(&site, None, image_form("", "foto.jpg", &picture(JPEG))).await;

    assert_sent_to(&response, "/entrar?destino=problema-1");
    assert_nothing_kept(&site).await;
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_member_on_an_older_privacy_notice_is_asked_to_accept_it_first(pool: PgPool) {
    let ana = ana_and_her_problem(&pool).await;
    consent_to_the_older_notice(&pool).await;
    let site = Site::new(&pool);

    let response = add(&site, &ana, "", &picture(JPEG)).await;

    assert_sent_to(&response, "/privacidad/aceptar");
    assert_nothing_kept(&site).await;
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_blocked_poster_is_sent_to_the_edit_page_as_an_edit_is(pool: PgPool) {
    let ana = ana_and_her_problem(&pool).await;
    block(&pool, "Ana").await;
    let site = Site::new(&pool);

    let response = add(&site, &ana, "", &picture(JPEG)).await;

    assert_sent_to(&response, &format!("{PAGE}/editar?error=bloqueado"));
    assert_nothing_kept(&site).await;
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn someone_other_than_the_poster_is_sent_to_the_bare_address(pool: PgPool) {
    ana_and_her_problem(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;
    let site = Site::new(&pool);

    let response = add(&site, &beto, "", &picture(JPEG)).await;

    assert_sent_to(&response, "/problemas/1");
    assert_nothing_kept(&site).await;
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_hidden_problem_takes_no_image_and_its_poster_is_told_so_on_its_page(pool: PgPool) {
    let ana = ana_and_her_problem(&pool).await;
    hide_the_first(&pool).await;
    let site = Site::new(&pool);

    let response = add(&site, &ana, "", &picture(JPEG)).await;

    assert_sent_to(&response, &format!("{PAGE}?error=edicion-oculto"));
    assert_nothing_kept(&site).await;
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_fourth_image_is_sent_back_to_the_form(pool: PgPool) {
    let ana = ana_and_her_problem(&pool).await;
    images_already_there(&pool, 3).await;
    let site = Site::new(&pool);

    let response = add(&site, &ana, "", &picture(JPEG)).await;

    assert_sent_to(&response, FORM_PAGE);
    assert_eq!(stored_keys(&site).await, Vec::<String>::new());
    assert_eq!(rows(&pool).await, (3, 0));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_file_over_8_mb_is_sent_back_as_too_heavy(pool: PgPool) {
    let ana = ana_and_her_problem(&pool).await;
    let site = Site::new(&pool);
    let mut heavy = picture(JPEG);
    heavy.resize(8_000_001, 0);

    let response = add(&site, &ana, "", &heavy).await;

    assert_sent_to(&response, &format!("{FORM_PAGE}?error=pesada"));
    assert_nothing_kept(&site).await;
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_body_that_ends_in_the_middle_of_the_file_is_sent_back_as_too_heavy(pool: PgPool) {
    let ana = ana_and_her_problem(&pool).await;
    let site = Site::new(&pool);
    let file = picture(JPEG);
    let mut cut = image_form_up_to_the_file("La esquina", "foto.jpg");
    cut.extend_from_slice(&file[..file.len() / 2]);

    let response = upload(&site, Some(&ana.cookie), cut).await;

    assert_sent_to(&response, &format!("{FORM_PAGE}?error=pesada"));
    assert_nothing_kept(&site).await;
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_file_that_is_no_picture_the_site_reads_is_sent_back_as_unreadable(pool: PgPool) {
    let ana = ana_and_her_problem(&pool).await;
    let site = Site::new(&pool);

    for file in ["not-a-picture.jpg", "picture.gif", "picture.svg"] {
        let response = add(&site, &ana, "", &picture(file)).await;

        assert_sent_to(&response, &format!("{FORM_PAGE}?error=ilegible"));
    }
    assert_nothing_kept(&site).await;
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_description_of_201_characters_is_sent_back_and_one_of_200_is_kept(pool: PgPool) {
    let ana = ana_and_her_problem(&pool).await;
    let site = Site::new(&pool);

    let refused = add(&site, &ana, &"ñ".repeat(201), &picture(JPEG)).await;

    assert_sent_to(&refused, &format!("{FORM_PAGE}?error=descripcion-larga"));
    assert_nothing_kept(&site).await;

    let kept = add(&site, &ana, &"ñ".repeat(200), &picture(JPEG)).await;

    assert_sent_to(&kept, ADDED);
    let problem = read(&pool, None).await;
    assert_eq!(problem["images"][0]["description"], "ñ".repeat(200));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_body_that_is_not_a_multipart_form_is_a_bad_request(pool: PgPool) {
    let ana = ana_and_her_problem(&pool).await;
    let site = Site::new(&pool);
    let request = from_the_site(Method::POST, "/api/v1/problems/1/images")
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .header(header::COOKIE, &ana.cookie)
        .body(Body::from("description=La+esquina"))
        .unwrap();

    let response = site.send_from(NODE_PEER, request).await;

    assert_eq!(response.status, StatusCode::BAD_REQUEST);
    assert_nothing_kept(&site).await;
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_form_with_no_file_is_a_bad_request(pool: PgPool) {
    let ana = ana_and_her_problem(&pool).await;
    let site = Site::new(&pool);
    let body = format!(
        "--{b}\r\nContent-Disposition: form-data; name=\"description\"\r\n\r\nLa esquina\r\n--{b}--\r\n",
        b = common::BOUNDARY
    );

    let response = upload(&site, Some(&ana.cookie), body.into_bytes()).await;

    assert_eq!(response.status, StatusCode::BAD_REQUEST);
    assert_nothing_kept(&site).await;
}

// The whole body is read before anything is refused, or Node answers its bare 500 in place of
// the 303 (spec #281, "What is accepted").

/// Sends `body` to the **Problem** numbered 1 as `cookie`'s Member, or nobody, in pieces of
/// 4 KiB, and answers the response and how many of the body's bytes the route read.
async fn upload_in_pieces(
    site: &Site,
    cookie: Option<&str>,
    body: Vec<u8>,
) -> (TestResponse, usize) {
    let (mut sender, channel) = Channel::<Bytes, std::convert::Infallible>::new(1);
    let pieces: Vec<Bytes> = body.chunks(4096).map(Bytes::copy_from_slice).collect();
    tokio::spawn(async move {
        for piece in pieces {
            if sender.send_data(piece).await.is_err() {
                break;
            }
        }
    });
    let read = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&read);
    let body = channel.map_frame(move |frame| {
        if let Some(data) = frame.data_ref() {
            counted.fetch_add(data.len(), Ordering::SeqCst);
        }
        frame
    });
    let response = site
        .send_from(NODE_PEER, uploading("1", Body::new(body), cookie))
        .await;
    (response, read.load(Ordering::SeqCst))
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn every_refusal_that_depends_on_the_session_comes_with_the_whole_body_read(pool: PgPool) {
    ana_and_her_problem(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;
    let carla = logged_in_member(&pool, "Carla").await;
    block(&pool, "Carla").await;
    sqlx::query("UPDATE problems SET posted_by = $1")
        .bind(carla.member.id().as_uuid())
        .execute(&pool)
        .await
        .unwrap();
    let body = image_form("La esquina", "foto.jpg", &picture(JPEG));
    let site = Site::new(&pool);

    let cases = [
        (None, "/entrar?destino=problema-1"),
        (Some(&beto.cookie), "/problemas/1"),
        (
            Some(&carla.cookie),
            "/problemas/1-falta-alumbrado-en-el-parque/editar?error=bloqueado",
        ),
    ];
    for (cookie, location) in cases {
        let (response, read) =
            upload_in_pieces(&site, cookie.map(String::as_str), body.clone()).await;

        assert_sent_to(&response, location);
        assert_eq!(read, body.len(), "{location}");
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_refusals_of_consent_and_of_a_hidden_problem_come_with_the_whole_body_read(
    pool: PgPool,
) {
    let ana = ana_and_her_problem(&pool).await;
    let body = image_form("La esquina", "foto.jpg", &picture(JPEG));
    let site = Site::new(&pool);

    hide_the_first(&pool).await;
    let (hidden, read) = upload_in_pieces(&site, Some(&ana.cookie), body.clone()).await;
    assert_sent_to(&hidden, &format!("{PAGE}?error=edicion-oculto"));
    assert_eq!(read, body.len());

    consent_to_the_older_notice(&pool).await;
    let (consent, read) = upload_in_pieces(&site, Some(&ana.cookie), body.clone()).await;
    assert_sent_to(&consent, "/privacidad/aceptar");
    assert_eq!(read, body.len());
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_body_cut_short_by_a_visitor_logged_out_is_answered_as_logged_out(pool: PgPool) {
    ana_and_her_problem(&pool).await;
    let site = Site::new(&pool);
    let mut cut = image_form_up_to_the_file("", "foto.jpg");
    cut.extend_from_slice(&picture(JPEG)[..1000]);

    let response = upload(&site, None, cut).await;

    assert_sent_to(&response, "/entrar?destino=problema-1");
}
