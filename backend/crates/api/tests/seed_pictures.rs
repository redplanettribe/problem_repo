//! The dev seed's sample pictures (spec #281, "Locally"; story 62; spec #333, "Locally"), put
//! by `seed-pictures` after `backend/seeds/dev.sql`, on a freshly migrated Postgres per test with
//! the memory store: what the reads of the sample **Problems**, of a sample **Solution** and of
//! vecina's **Public page** then show,
//! what each address answers, that seeding again changes nothing, and that the store holds no
//! object no row points at.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use api::{SeededPictures, StoreAdapter, seed_pictures};
use axum::http::{Method, StatusCode, header};
use serde_json::Value;
use sqlx::PgPool;

use common::{
    NODE_PEER, Site, from_the_site, image_form, multipart_type, picture, seeded_vecina, send,
    stored_keys,
};

/// Seeds the sample pictures into `site`, as `just seed` does after `dev.sql`.
async fn seed(site: &Site) -> SeededPictures {
    seed_pictures(
        &site.pool,
        &StoreAdapter::Memory(site.images.clone()),
        &site.cleaner,
    )
    .await
    .unwrap()
}

/// The read of the **Problem** numbered `number`, as `cookie`'s **Member** or nobody reads it.
async fn read(site: &Site, number: i64, cookie: Option<&str>) -> Value {
    read_at(site, &format!("/api/v1/problems/{number}"), cookie).await
}

/// The read of the **Solution** numbered `number`, as [`read`] is a **Problem's**.
async fn read_solution(site: &Site, number: i64, cookie: Option<&str>) -> Value {
    read_at(site, &format!("/api/v1/solutions/{number}"), cookie).await
}

async fn read_at(site: &Site, uri: &str, cookie: Option<&str>) -> Value {
    let response = send(&site.pool, Method::GET, uri, cookie).await;
    assert_eq!(response.status, StatusCode::OK, "{uri}");
    response.body
}

/// The keys of the **Images** `post`'s read lists, in its order.
fn keys(post: &Value) -> Vec<String> {
    post["images"]
        .as_array()
        .unwrap()
        .iter()
        .map(|image| image["key"].as_str().unwrap().to_owned())
        .collect()
}

/// What the address `uri` answers `cookie`'s **Member**, or nobody, from `site`'s store.
async fn fetch(site: &Site, uri: &str, cookie: Option<&str>) -> StatusCode {
    let mut request = from_the_site(Method::GET, uri);
    if let Some(cookie) = cookie {
        request = request.header(header::COOKIE, cookie);
    }
    site.send_from(NODE_PEER, request.body(axum::body::Body::empty()).unwrap())
        .await
        .status
}

/// The name of every object a row points at now, in order.
async fn held_objects(pool: &PgPool) -> Vec<String> {
    let mut objects: Vec<String> = sqlx::query_scalar::<_, String>(
        "SELECT 'images/' || key || '/1600.jpg' FROM problem_images
         UNION ALL SELECT 'images/' || key || '/400.jpg' FROM problem_images
         UNION ALL SELECT 'avatars/' || avatar_key || '.jpg' FROM members
                   WHERE avatar_key IS NOT NULL",
    )
    .fetch_all(pool)
    .await
    .unwrap();
    objects.sort();
    objects
}

/// Every row of the **Images** and every **Avatar** key, as text, in order.
async fn picture_rows(pool: &PgPool) -> Vec<String> {
    sqlx::query_scalar::<_, String>(
        "SELECT concat_ws(' ', i.key, p.number, s.number, i.description, i.width, i.height,
                          i.added_at)
         FROM problem_images i
         LEFT JOIN problems p ON p.id = i.problem_id
         LEFT JOIN solutions s ON s.id = i.solution_id
         UNION ALL
         SELECT concat_ws(' ', username, avatar_key) FROM members WHERE avatar_key IS NOT NULL
         ORDER BY 1",
    )
    .fetch_all(pool)
    .await
    .unwrap()
}

#[sqlx::test(
    migrator = "api::MIGRATOR",
    fixtures(path = "../../../seeds", scripts("dev"))
)]
async fn the_sample_problems_read_three_one_and_one_images_and_each_address_answers(pool: PgPool) {
    let site = Site::new(&pool);
    let vecina = seeded_vecina(&pool).await;

    let seeded = seed(&site).await;

    assert_eq!(
        seeded,
        SeededPictures {
            images: 7,
            avatars: 1
        }
    );
    let three = read(&site, 1, None).await;
    let one = read(&site, 4, None).await;
    let hidden = read(&site, 3, Some(&vecina.cookie)).await;
    assert_eq!(
        (keys(&three).len(), keys(&one).len(), keys(&hidden).len()),
        (3, 1, 1)
    );
    for (problem, cookie) in [
        (&three, None),
        (&one, None),
        (&hidden, Some(&*vecina.cookie)),
    ] {
        for key in keys(problem) {
            for size in ["1600", "400"] {
                let uri = format!("/api/v1/images/{key}/{size}.jpg");
                assert_eq!(fetch(&site, &uri, cookie).await, StatusCode::OK, "{uri}");
            }
        }
    }
}

#[sqlx::test(
    migrator = "api::MIGRATOR",
    fixtures(path = "../../../seeds", scripts("dev"))
)]
async fn the_problem_with_three_holds_a_tall_one_and_a_wide_one_and_the_one_a_description(
    pool: PgPool,
) {
    let site = Site::new(&pool);
    seed(&site).await;

    let three = read(&site, 1, None).await;
    let shapes: Vec<(i64, i64)> = three["images"]
        .as_array()
        .unwrap()
        .iter()
        .map(|image| {
            (
                image["width"].as_i64().unwrap(),
                image["height"].as_i64().unwrap(),
            )
        })
        .collect();
    assert!(
        shapes.iter().any(|(width, height)| height > width),
        "{shapes:?}"
    );
    assert!(
        shapes.iter().any(|(width, height)| width > height),
        "{shapes:?}"
    );
    let one = read(&site, 4, None).await;
    assert!(one["images"][0]["description"].is_string(), "{one}");
}

#[sqlx::test(
    migrator = "api::MIGRATOR",
    fixtures(path = "../../../seeds", scripts("dev"))
)]
async fn a_sample_solution_shows_a_tall_image_then_a_wide_one_and_another_has_none(pool: PgPool) {
    let site = Site::new(&pool);
    let vecina = seeded_vecina(&pool).await;
    seed(&site).await;

    let shown = read_solution(&site, 2, Some(&vecina.cookie)).await;
    let images = shown["images"].as_array().unwrap();
    assert_eq!(images.len(), 2, "{shown}");
    assert!(images[0]["height"].as_i64() > images[0]["width"].as_i64());
    assert_eq!(images[0]["description"], Value::Null);
    assert!(images[1]["width"].as_i64() > images[1]["height"].as_i64());
    assert!(images[1]["description"].is_string(), "{shown}");
    for key in keys(&shown) {
        for size in ["1600", "400"] {
            let uri = format!("/api/v1/images/{key}/{size}.jpg");
            assert_eq!(fetch(&site, &uri, None).await, StatusCode::OK, "{uri}");
        }
    }
    // Its poster has room for one more.
    assert_eq!(
        shown["imageAdding"],
        serde_json::json!({ "refusal": null, "wait": null })
    );

    assert_eq!(
        keys(&read_solution(&site, 3, None).await),
        Vec::<String>::new()
    );
}

#[sqlx::test(
    migrator = "api::MIGRATOR",
    fixtures(path = "../../../seeds", scripts("dev"))
)]
async fn the_hidden_sample_problems_image_answers_404_logged_out(pool: PgPool) {
    let site = Site::new(&pool);
    let vecina = seeded_vecina(&pool).await;
    seed(&site).await;

    let key = keys(&read(&site, 3, Some(&vecina.cookie)).await).remove(0);

    for size in ["1600", "400"] {
        let uri = format!("/api/v1/images/{key}/{size}.jpg");
        assert_eq!(
            fetch(&site, &uri, None).await,
            StatusCode::NOT_FOUND,
            "{uri}"
        );
    }
}

#[sqlx::test(
    migrator = "api::MIGRATOR",
    fixtures(path = "../../../seeds", scripts("dev"))
)]
async fn vecinas_public_page_carries_an_avatar_whose_address_answers(pool: PgPool) {
    let site = Site::new(&pool);
    seed(&site).await;

    let page = send(&pool, Method::GET, "/api/v1/members/vecina/problems", None).await;
    let key = page.body["avatarKey"]
        .as_str()
        .expect("an Avatar")
        .to_owned();

    let uri = format!("/api/v1/avatars/{key}.jpg");
    assert_eq!(fetch(&site, &uri, None).await, StatusCode::OK);
    for other in ["tendera", "ciclista"] {
        let page = send(
            &pool,
            Method::GET,
            &format!("/api/v1/members/{other}/problems"),
            None,
        )
        .await;
        assert_eq!(page.body["avatarKey"], Value::Null, "{other}");
    }
}

#[sqlx::test(
    migrator = "api::MIGRATOR",
    fixtures(path = "../../../seeds", scripts("dev"))
)]
async fn the_store_holds_the_objects_of_the_rows_and_nothing_else(pool: PgPool) {
    let site = Site::new(&pool);

    seed(&site).await;

    let held = held_objects(&pool).await;
    assert_eq!(held.len(), 7 * 2 + 1);
    assert_eq!(stored_keys(&site).await, held);
}

#[sqlx::test(
    migrator = "api::MIGRATOR",
    fixtures(path = "../../../seeds", scripts("dev"))
)]
async fn seeding_again_leaves_the_same_rows_and_the_same_objects(pool: PgPool) {
    let site = Site::new(&pool);
    seed(&site).await;
    let rows = picture_rows(&pool).await;
    let objects = stored_keys(&site).await;

    seed(&site).await;

    assert_eq!(picture_rows(&pool).await, rows);
    assert_eq!(stored_keys(&site).await, objects);
}

/// What `just db-reset` leaves: the seed on a fresh database and an empty store holds the same
/// rows on every machine, so a second database seeded from scratch is the first one again.
#[sqlx::test(
    migrator = "api::MIGRATOR",
    fixtures(path = "../../../seeds", scripts("dev"))
)]
async fn seeding_from_scratch_leaves_fixed_rows(pool: PgPool) {
    let site = Site::new(&pool);

    seed(&site).await;

    let rows = picture_rows(&pool).await;
    assert_eq!(rows.len(), 8);
    let keys: Vec<&str> = rows
        .iter()
        .map(|row| row.split(' ').next().unwrap())
        .collect();
    assert_eq!(
        keys,
        [
            "5eed0000000000000000000000000101",
            "5eed0000000000000000000000000102",
            "5eed0000000000000000000000000103",
            "5eed0000000000000000000000000301",
            "5eed0000000000000000000000000401",
            "5eed0000000000000000000000000e21",
            "5eed0000000000000000000000000e22",
            "vecina",
        ]
    );
    assert!(
        rows[7].ends_with("5eed00000000000000000000000000a1"),
        "{rows:?}"
    );
}

#[sqlx::test(
    migrator = "api::MIGRATOR",
    fixtures(path = "../../../seeds", scripts("dev"))
)]
async fn a_sample_post_that_is_gone_or_full_and_an_avatar_already_chosen_leave_no_object(
    pool: PgPool,
) {
    let site = Site::new(&pool);
    sqlx::query("DELETE FROM problems WHERE number = 4")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("DELETE FROM solutions WHERE number = 2")
        .execute(&pool)
        .await
        .unwrap();
    for key in ["a".repeat(32), "b".repeat(32), "c".repeat(32)] {
        sqlx::query(
            "INSERT INTO problem_images (key, problem_id, width, height, added_at)
             SELECT $1, id, 1600, 1200, '2026-12-13T12:00:00Z' FROM problems WHERE number = 3",
        )
        .bind(key)
        .execute(&pool)
        .await
        .unwrap();
    }
    sqlx::query("UPDATE members SET avatar_key = $1 WHERE username = 'vecina'")
        .bind("d".repeat(32))
        .execute(&pool)
        .await
        .unwrap();

    let seeded = seed(&site).await;

    assert_eq!(
        seeded,
        SeededPictures {
            images: 3,
            avatars: 0
        }
    );
    let hidden: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM problem_images i JOIN problems p ON p.id = i.problem_id
         WHERE p.number = 3",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(hidden, 3);
    let avatar: String =
        sqlx::query_scalar("SELECT avatar_key FROM members WHERE username = 'vecina'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(avatar, "d".repeat(32));
    let objects = stored_keys(&site).await;
    assert_eq!(objects.len(), 3 * 2, "{objects:?}");
    assert!(
        objects.iter().all(|object| object.contains("5eed")),
        "{objects:?}"
    );
}

#[sqlx::test(
    migrator = "api::MIGRATOR",
    fixtures(path = "../../../seeds", scripts("dev"))
)]
async fn vecina_can_still_add_an_image_to_her_problem_with_one(pool: PgPool) {
    let site = Site::new(&pool);
    let vecina = seeded_vecina(&pool).await;
    seed(&site).await;

    let problem = read(&site, 4, Some(&vecina.cookie)).await;
    assert_eq!(
        problem["imageAdding"],
        serde_json::json!({ "refusal": null, "wait": null })
    );
    let request = from_the_site(Method::POST, "/api/v1/problems/4/images")
        .header(header::CONTENT_TYPE, multipart_type())
        .header(header::COOKIE, &vecina.cookie)
        .body(axum::body::Body::from(image_form(
            "",
            "small.webp",
            &picture("small.webp"),
        )))
        .unwrap();
    let response = site.send_from(NODE_PEER, request).await;

    assert_eq!(response.status, StatusCode::SEE_OTHER);
    assert!(
        response
            .header(header::LOCATION)
            .ends_with("?aviso=foto-agregada"),
        "{}",
        response.header(header::LOCATION)
    );
    assert_eq!(keys(&read(&site, 4, None).await).len(), 2);
}

#[sqlx::test(
    migrator = "api::MIGRATOR",
    fixtures(path = "../../../seeds", scripts("dev"))
)]
async fn the_seed_logs_no_upload_so_no_sample_member_is_nearer_a_cap(pool: PgPool) {
    let site = Site::new(&pool);

    seed(&site).await;

    let uploads: i64 = sqlx::query_scalar("SELECT count(*) FROM picture_uploads")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(uploads, 0);
}
