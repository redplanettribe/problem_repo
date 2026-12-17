//! The **Images** of a **Solution**, on a freshly migrated Postgres per test with the memory
//! store and the sample **Repositories** in the hosts' place: its poster adding one and deleting
//! one through the routes under `/api/v1/solutions`, where each outcome sends the browser, what
//! the read of the **Solution** then lists, who its addresses answer, the caps it shares with a
//! **Problem's** **Images**, a maintainer erasing one with `backend image remove`, and what
//! removing the **Solution** and the hourly cleanup leave in the store.
//!
//! The rules themselves are a **Problem's**, proved in `images.rs`, `image_deleting.rs` and
//! `image_serving.rs`; here is that a **Solution** is held to them, and what is its own.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use api::{
    ImageToRemove, MemberToBlock, SolutionToHide, SolutionToRemove, StoreAdapter,
    block_by_username, hide_solution_by_number, remove_image_by_key, remove_solution_by_number,
};
use axum::body::Body;
use axum::http::{Method, StatusCode, header};
use domain::images::application::ObjectStore;
use domain::problems::PostNumber;
use serde_json::{Value, json};
use sqlx::PgPool;
use time::Duration;

use common::{
    LoggedIn, NODE_PEER, Site, TestResponse, assert_sent_to, from_the_site, image_form,
    logged_in_member, multipart_type, percent_encoded, picture, send, stored_keys,
};

/// The page of the **Solution** each test adds to, numbered 1 and named "Mapa de la basura".
const PAGE: &str = "/soluciones/1-mapa-de-la-basura";

/// Where the browser is sent once an **Image** is added to it.
const ADDED: &str = "/soluciones/1-mapa-de-la-basura?aviso=imagen-agregada";

/// Where it is sent once one is deleted.
const DELETED: &str = "/soluciones/1-mapa-de-la-basura?aviso=imagen-eliminada";

/// The form that adds an **Image** to it.
const FORM_PAGE: &str = "/soluciones/1-mapa-de-la-basura/imagen";

/// The form that adds an **Image** to José's **Problem**, numbered 2.
const PROBLEM_FORM_PAGE: &str = "/problemas/2-no-pasa-el-bus/foto";

/// A sample **Repository** (CONTRIBUTING.md).
const MAP: &str = "https://github.com/minka-ec/mapa-basura";

/// A JPEG, upright 1000 by 2000, with a GPS position.
const JPEG: &str = "sideways-with-gps.jpg";

/// Ana, who posted the **Problem** numbered 1, and José, who posted the **Solution** numbered 1
/// for it an hour ago, and the **Problem** numbered 2.
struct People {
    ana: LoggedIn,
    jose: LoggedIn,
}

async fn joses_solution(pool: &PgPool) -> People {
    let ana = logged_in_member(pool, "Ana").await;
    let jose = logged_in_member(pool, "José").await;
    for (title, poster) in [
        ("Falta alumbrado en el parque", &ana),
        ("No pasa el bus", &jose),
    ] {
        sqlx::query(
            "INSERT INTO problems (title, description, posted_by, created_at, updated_at)
             VALUES ($1, 'Así.', $2, now() - interval '9 days', now() - interval '9 days')",
        )
        .bind(title)
        .bind(poster.member.id().as_uuid())
        .execute(pool)
        .await
        .unwrap();
    }
    let form = format!(
        "repository={}&name=Mapa+de+la+basura&description=Muestra+el+camino.",
        percent_encoded(MAP)
    );
    for uri in [
        "/api/v1/problems/1/solutions/check",
        "/api/v1/problems/1/solutions",
    ] {
        let request = from_the_site(Method::POST, uri)
            .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
            .header(header::COOKIE, &jose.cookie)
            .body(Body::from(form.clone()))
            .unwrap();
        Site::new(pool).send_from(NODE_PEER, request).await;
    }
    sqlx::query(
        "UPDATE solutions SET created_at = created_at - interval '1 hour',
                              updated_at = updated_at - interval '1 hour'",
    )
    .execute(pool)
    .await
    .unwrap();
    People { ana, jose }
}

/// `cookie`'s Member, or nobody, sends the form that adds `file`, described as `description`,
/// to the post at `post`, as `/api/v1/solutions/1`.
async fn add_to(
    site: &Site,
    post: &str,
    cookie: Option<&str>,
    description: &str,
    file: &[u8],
) -> TestResponse {
    let mut request = from_the_site(Method::POST, &format!("{post}/images"))
        .header(header::CONTENT_TYPE, multipart_type());
    if let Some(cookie) = cookie {
        request = request.header(header::COOKIE, cookie);
    }
    let body = image_form(description, "captura.jpg", file);
    site.send_from(NODE_PEER, request.body(Body::from(body)).unwrap())
        .await
}

/// `member` adds [`JPEG`], with no description, to the **Solution** numbered 1.
async fn add(site: &Site, member: &LoggedIn) -> TestResponse {
    add_to(
        site,
        "/api/v1/solutions/1",
        Some(&member.cookie),
        "",
        &picture(JPEG),
    )
    .await
}

/// `member` adds [`JPEG`] to their **Problem** numbered 2.
async fn add_to_the_problem(site: &Site, member: &LoggedIn) -> TestResponse {
    add_to(
        site,
        "/api/v1/problems/2",
        Some(&member.cookie),
        "",
        &picture(JPEG),
    )
    .await
}

/// `cookie`'s Member, or nobody, presses "Sí, eliminar" on the **Image** keyed `key` of the
/// **Solution** numbered 1.
async fn delete(site: &Site, cookie: Option<&str>, key: &str) -> TestResponse {
    let uri = format!("/api/v1/solutions/1/images/{key}/delete");
    let mut request = from_the_site(Method::POST, &uri);
    if let Some(cookie) = cookie {
        request = request.header(header::COOKIE, cookie);
    }
    site.send_from(NODE_PEER, request.body(Body::empty()).unwrap())
        .await
}

/// The **Solution** numbered 1 as `cookie`'s Member, or nobody, reads it.
async fn read(pool: &PgPool, cookie: Option<&str>) -> Value {
    let response = send(pool, Method::GET, "/api/v1/solutions/1", cookie).await;
    assert_eq!(response.status, StatusCode::OK);
    response.body
}

/// The key of each **Image** the read of the **Solution** lists to its poster, in its order.
async fn keys(pool: &PgPool, poster: &LoggedIn) -> Vec<String> {
    read(pool, Some(&poster.cookie)).await["images"]
        .as_array()
        .unwrap()
        .iter()
        .map(|image| image["key"].as_str().unwrap().to_owned())
        .collect()
}

/// What `cookie`'s Member, or nobody, is answered at the 1600 px address of the **Image**
/// keyed `key`.
async fn fetch(site: &Site, key: &str, cookie: Option<&str>) -> StatusCode {
    let uri = format!("/api/v1/images/{key}/1600.jpg");
    let mut request = from_the_site(Method::GET, &uri);
    if let Some(cookie) = cookie {
        request = request.header(header::COOKIE, cookie);
    }
    site.send_from(NODE_PEER, request.body(Body::empty()).unwrap())
        .await
        .status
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

/// Stores `count` **Images** on the **Solution** numbered 1, with keys of their own and no
/// objects, as if added before.
async fn images_already_there(pool: &PgPool, count: u8) {
    for seed in 0..count {
        sqlx::query(
            "INSERT INTO problem_images (key, solution_id, width, height, added_at)
             SELECT $1, id, 1600, 1200, now() - interval '1 hour' FROM solutions WHERE number = 1",
        )
        .bind(format!("{seed:032x}"))
        .execute(pool)
        .await
        .unwrap();
    }
}

/// What `backend solution hide --number 1 --reason personal-data` runs.
async fn hide_the_solution(pool: &PgPool) {
    let solution = SolutionToHide::read("1", "personal-data", None).unwrap();
    hide_solution_by_number(pool, &solution).await.unwrap();
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_poster_adds_an_image_and_the_read_lists_it_with_no_description_of_its_own(
    pool: PgPool,
) {
    let People { ana, jose } = joses_solution(&pool).await;
    let site = Site::new(&pool);

    let added = add(&site, &jose).await;

    assert_sent_to(&added, ADDED);
    let solution = read(&pool, Some(&jose.cookie)).await;
    let images = solution["images"].as_array().unwrap();
    assert_eq!(images.len(), 1);
    let key = images[0]["key"].as_str().unwrap();
    // Null, so the page gives the default alt, "Imagen de la Solución: <name>".
    assert_eq!(
        images[0],
        json!({ "key": key, "description": null, "width": 800, "height": 1600 })
    );
    assert_eq!(
        solution["imageAdding"],
        json!({ "refusal": null, "wait": null })
    );
    // As an edit marks it.
    assert!(solution["editedAt"].is_string());
    assert_eq!(
        stored_keys(&site).await,
        [
            format!("images/{key}/1600.jpg"),
            format!("images/{key}/400.jpg")
        ]
    );
    // Anyone reads it and fetches it, and only the poster is told about adding.
    for cookie in [None, Some(ana.cookie.as_str())] {
        let read = read(&pool, cookie).await;
        assert_eq!(read["images"], solution["images"]);
        assert_eq!(read["imageAdding"], Value::Null);
        assert_eq!(fetch(&site, key, cookie).await, StatusCode::OK);
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_description_is_kept_as_one_line_and_the_images_are_listed_in_upload_order(pool: PgPool) {
    let People { jose, .. } = joses_solution(&pool).await;
    let site = Site::new(&pool);
    images_already_there(&pool, 1).await;

    let added = add_to(
        &site,
        "/api/v1/solutions/1",
        Some(&jose.cookie),
        "  El mapa\r\n  con las rutas ",
        &picture(JPEG),
    )
    .await;

    assert_sent_to(&added, ADDED);
    let solution = read(&pool, None).await;
    let images = solution["images"].as_array().unwrap();
    assert_eq!(images[0]["key"], format!("{:032x}", 0));
    assert_eq!(images[1]["description"], "El mapa con las rutas");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_fourth_image_is_refused_and_the_read_says_three(pool: PgPool) {
    let People { jose, .. } = joses_solution(&pool).await;
    let site = Site::new(&pool);
    images_already_there(&pool, 3).await;

    let refused = add(&site, &jose).await;

    assert_sent_to(&refused, FORM_PAGE);
    assert_eq!(rows(&pool).await, (3, 0));
    assert_eq!(stored_keys(&site).await, Vec::<String>::new());
    assert_eq!(
        read(&pool, Some(&jose.cookie)).await["imageAdding"],
        json!({ "refusal": "three", "wait": null })
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn two_uploads_at_once_to_a_solution_with_two_images_leave_three(pool: PgPool) {
    let People { jose, .. } = joses_solution(&pool).await;
    let site = Site::new(&pool);
    images_already_there(&pool, 2).await;

    let (first, second) = tokio::join!(add(&site, &jose), add(&site, &jose));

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
async fn another_member_and_a_logged_out_browser_add_nothing(pool: PgPool) {
    let People { ana, .. } = joses_solution(&pool).await;
    let site = Site::new(&pool);

    let by_ana = add(&site, &ana).await;
    let by_nobody = add_to(&site, "/api/v1/solutions/1", None, "", &picture(JPEG)).await;

    // As the edit route answers a Solution that is not theirs, and nobody logged in.
    assert_sent_to(&by_ana, "/soluciones/1");
    assert_sent_to(&by_nobody, "/entrar?destino=solucion-1");
    assert_eq!(rows(&pool).await, (0, 0));
    assert_eq!(stored_keys(&site).await, Vec::<String>::new());
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_number_of_a_problem_names_no_solution(pool: PgPool) {
    let People { jose, .. } = joses_solution(&pool).await;
    let site = Site::new(&pool);

    // José posted the Problem numbered 2, and no Solution has that number.
    let refused = add_to(
        &site,
        "/api/v1/solutions/2",
        Some(&jose.cookie),
        "",
        &picture(JPEG),
    )
    .await;
    let not_a_number = add_to(
        &site,
        "/api/v1/solutions/01",
        Some(&jose.cookie),
        "",
        &picture(JPEG),
    )
    .await;

    assert_sent_to(&refused, "/soluciones/2");
    assert_eq!(not_a_number.status, StatusCode::NOT_FOUND);
    assert_eq!(rows(&pool).await, (0, 0));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_refused_file_a_blocked_poster_and_an_older_consent_are_answered_as_for_a_problem(
    pool: PgPool,
) {
    let People { jose, .. } = joses_solution(&pool).await;
    let site = Site::new(&pool);

    let unreadable = add_to(
        &site,
        "/api/v1/solutions/1",
        Some(&jose.cookie),
        "",
        b"not a picture",
    )
    .await;
    let long = add_to(
        &site,
        "/api/v1/solutions/1",
        Some(&jose.cookie),
        &"a".repeat(201),
        &picture(JPEG),
    )
    .await;
    let block = MemberToBlock::read("José", "spam", None).unwrap();
    block_by_username(&pool, &common::block_list_key(), &block)
        .await
        .unwrap();
    let blocked = add(&site, &jose).await;
    sqlx::query("UPDATE members SET consent_version = $1")
        .bind(i64::from(api::CONSENT_VERSION) - 1)
        .execute(&pool)
        .await
        .unwrap();
    let on_an_older_notice = add(&site, &jose).await;

    assert_sent_to(&unreadable, &format!("{FORM_PAGE}?error=ilegible"));
    assert_sent_to(&long, &format!("{FORM_PAGE}?error=descripcion-larga"));
    assert_sent_to(&blocked, &format!("{PAGE}/editar?error=bloqueado"));
    assert_sent_to(&on_an_older_notice, "/privacidad/aceptar");
    assert_eq!(rows(&pool).await, (0, 0));
    assert_eq!(stored_keys(&site).await, Vec::<String>::new());
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn uploads_to_a_problem_and_to_a_solution_count_toward_the_one_cap_of_the_member(
    pool: PgPool,
) {
    // José consented today, so three Images are his day's.
    let People { jose, .. } = joses_solution(&pool).await;
    let site = Site::new(&pool);
    assert_sent_to(&add(&site, &jose).await, ADDED);
    assert!(
        add_to_the_problem(&site, &jose)
            .await
            .header(header::LOCATION)
            .ends_with("?aviso=foto-agregada")
    );
    assert_sent_to(&add(&site, &jose).await, ADDED);

    let fourth_to_the_solution = add(&site, &jose).await;
    let fourth_to_the_problem = add_to_the_problem(&site, &jose).await;

    assert_sent_to(
        &fourth_to_the_solution,
        &format!("{FORM_PAGE}?error=limite-primer-dia&horas=24"),
    );
    assert_sent_to(
        &fourth_to_the_problem,
        &format!("{PROBLEM_FORM_PAGE}?error=limite-primer-dia&horas=24"),
    );
    assert_eq!(rows(&pool).await, (3, 3));
    assert_eq!(stored_keys(&site).await.len(), 6);
    // Both reads say so before he picks a file.
    for post in ["/api/v1/solutions/1", "/api/v1/problems/2"] {
        let read = send(&pool, Method::GET, post, Some(&jose.cookie)).await;
        assert_eq!(read.body["imageAdding"]["refusal"], "firstDay", "{post}");
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn uploads_to_a_problem_and_to_a_solution_count_toward_the_one_site_wide_cap(pool: PgPool) {
    let People { jose, .. } = joses_solution(&pool).await;
    let site = Site::new(&pool);
    // 98 uploads across the site in the last hour, by Members who left since.
    sqlx::query(
        "INSERT INTO picture_uploads (kind, member_id, uploaded_at)
         SELECT 'image', NULL, now() - interval '10 minutes' FROM generate_series(1, 98)",
    )
    .execute(&pool)
    .await
    .unwrap();
    assert!(
        add_to_the_problem(&site, &jose)
            .await
            .header(header::LOCATION)
            .ends_with("?aviso=foto-agregada")
    );

    // The hundredth of the hour fills the cap and is kept.
    let hundredth = add(&site, &jose).await;
    let to_the_solution = add(&site, &jose).await;
    let to_the_problem = add_to_the_problem(&site, &jose).await;

    assert_sent_to(&hundredth, ADDED);
    assert_sent_to(&to_the_solution, &format!("{FORM_PAGE}?error=limite-sitio"));
    assert_sent_to(
        &to_the_problem,
        &format!("{PROBLEM_FORM_PAGE}?error=limite-sitio"),
    );
    assert_eq!(rows(&pool).await, (2, 100));
    assert_eq!(
        read(&pool, Some(&jose.cookie)).await["imageAdding"],
        json!({ "refusal": "siteWide", "wait": null })
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_poster_deletes_an_image_and_its_addresses_answer_404(pool: PgPool) {
    let People { jose, .. } = joses_solution(&pool).await;
    let site = Site::new(&pool);
    add(&site, &jose).await;
    add(&site, &jose).await;
    let held = keys(&pool, &jose).await;

    let deleted = delete(&site, Some(&jose.cookie), &held[0]).await;

    assert_sent_to(&deleted, DELETED);
    assert_eq!(keys(&pool, &jose).await, held[1..]);
    for size in ["1600", "400"] {
        let uri = format!("/api/v1/images/{}/{size}.jpg", held[0]);
        let gone = send(&pool, Method::GET, &uri, Some(&jose.cookie)).await;
        assert_eq!(gone.status, StatusCode::NOT_FOUND, "{size}");
    }
    assert_eq!(
        stored_keys(&site).await,
        [
            format!("images/{}/1600.jpg", held[1]),
            format!("images/{}/400.jpg", held[1])
        ]
    );
    // The deleted one still counts toward his uploads of the day.
    assert_eq!(rows(&pool).await, (1, 2));
    assert_eq!(fetch(&site, &held[1], None).await, StatusCode::OK);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn nobody_but_the_poster_deletes_an_image_and_a_second_press_finds_none(pool: PgPool) {
    let People { ana, jose } = joses_solution(&pool).await;
    let site = Site::new(&pool);
    add(&site, &jose).await;
    let key = keys(&pool, &jose).await.remove(0);

    let by_ana = delete(&site, Some(&ana.cookie), &key).await;
    let by_nobody = delete(&site, None, &key).await;
    let not_a_key = delete(&site, Some(&jose.cookie), "not-a-key").await;

    assert_sent_to(&by_ana, "/soluciones/1");
    assert_sent_to(&by_nobody, "/entrar?destino=solucion-1");
    assert_eq!(not_a_key.status, StatusCode::NOT_FOUND);
    assert_eq!(keys(&pool, &jose).await, std::slice::from_ref(&key));
    assert_eq!(stored_keys(&site).await.len(), 2);

    assert_sent_to(&delete(&site, Some(&jose.cookie), &key).await, DELETED);
    let again = delete(&site, Some(&jose.cookie), &key).await;

    assert_sent_to(&again, "/soluciones/1");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn an_image_of_a_problem_is_not_deleted_through_the_solution_of_its_posters(pool: PgPool) {
    let People { jose, .. } = joses_solution(&pool).await;
    let site = Site::new(&pool);
    add_to_the_problem(&site, &jose).await;
    let problem = send(&pool, Method::GET, "/api/v1/problems/2", None).await;
    let key = problem.body["images"][0]["key"].as_str().unwrap();

    let refused = delete(&site, Some(&jose.cookie), key).await;

    assert_sent_to(&refused, "/soluciones/1");
    assert_eq!(rows(&pool).await, (1, 1));
    assert_eq!(fetch(&site, key, None).await, StatusCode::OK);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn an_image_of_a_hidden_solution_answers_its_poster_alone_who_cannot_add_another(
    pool: PgPool,
) {
    let People { ana, jose } = joses_solution(&pool).await;
    let site = Site::new(&pool);
    add(&site, &jose).await;
    let key = keys(&pool, &jose).await.remove(0);
    hide_the_solution(&pool).await;

    let to_nobody = fetch(&site, &key, None).await;
    let to_ana = fetch(&site, &key, Some(&ana.cookie)).await;
    let to_jose = fetch(&site, &key, Some(&jose.cookie)).await;
    let another = add(&site, &jose).await;

    assert_eq!(to_nobody, StatusCode::NOT_FOUND);
    assert_eq!(to_ana, StatusCode::NOT_FOUND);
    assert_eq!(to_jose, StatusCode::OK);
    assert_sent_to(&another, &format!("{PAGE}?error=edicion-oculto"));
    assert_eq!(rows(&pool).await, (1, 1));
    assert_eq!(stored_keys(&site).await.len(), 2);
    let solution = read(&pool, Some(&jose.cookie)).await;
    assert_eq!(solution["images"][0]["key"], key);
    assert_eq!(
        solution["imageAdding"],
        json!({ "refusal": "hidden", "wait": null })
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_poster_deletes_an_image_of_their_hidden_solution(pool: PgPool) {
    let People { jose, .. } = joses_solution(&pool).await;
    let site = Site::new(&pool);
    add(&site, &jose).await;
    let key = keys(&pool, &jose).await.remove(0);
    hide_the_solution(&pool).await;

    let deleted = delete(&site, Some(&jose.cookie), &key).await;

    assert_sent_to(&deleted, DELETED);
    assert_eq!(rows(&pool).await, (0, 1));
    assert_eq!(stored_keys(&site).await, Vec::<String>::new());
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_blocked_poster_still_deletes_an_image_of_their_solution(pool: PgPool) {
    let People { jose, .. } = joses_solution(&pool).await;
    let site = Site::new(&pool);
    add(&site, &jose).await;
    let key = keys(&pool, &jose).await.remove(0);
    let block = MemberToBlock::read("José", "spam", None).unwrap();
    block_by_username(&pool, &common::block_list_key(), &block)
        .await
        .unwrap();

    let deleted = delete(&site, Some(&jose.cookie), &key).await;

    assert_sent_to(&deleted, DELETED);
    assert_eq!(rows(&pool).await, (0, 1));
    assert_eq!(stored_keys(&site).await, Vec::<String>::new());
}

/// What `backend image remove --key <key>` runs, with `site`'s store.
async fn maintainer_removes(site: &Site, key: &str) -> PostNumber {
    let image = ImageToRemove::read(key).unwrap();
    let store = StoreAdapter::Memory(site.images.clone());
    remove_image_by_key(&site.pool, &store, &image)
        .await
        .unwrap()
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_maintainer_erases_an_image_and_it_is_gone_from_the_read_its_address_and_the_store(
    pool: PgPool,
) {
    let People { jose, .. } = joses_solution(&pool).await;
    let site = Site::new(&pool);
    images_on_both(&site, &jose).await;
    let held = keys(&pool, &jose).await;
    sqlx::query("UPDATE solutions SET edited_at = NULL")
        .execute(&pool)
        .await
        .unwrap();

    let removed = maintainer_removes(&site, &held[0]).await;

    assert_eq!(removed, PostNumber::solution(1));
    let solution = read(&pool, None).await;
    assert_eq!(solution["images"].as_array().unwrap().len(), 1);
    assert_eq!(solution["images"][0]["key"], held[1]);
    // The poster did not edit.
    assert_eq!(solution["editedAt"], Value::Null);
    assert_eq!(
        fetch(&site, &held[0], Some(&jose.cookie)).await,
        StatusCode::NOT_FOUND
    );
    assert_eq!(fetch(&site, &held[1], None).await, StatusCode::OK);
    let stored = stored_keys(&site).await;
    assert!(!stored.iter().any(|object| object.contains(&held[0])));
    // The other's two objects and the two of the Problem's.
    assert_eq!(stored.len(), 4);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_maintainer_erases_the_images_of_a_hidden_solution_posted_by_nobody(pool: PgPool) {
    let People { jose, .. } = joses_solution(&pool).await;
    let site = Site::new(&pool);
    let of_the_problem = images_on_both(&site, &jose).await;
    let held = keys(&pool, &jose).await;
    hide_the_solution(&pool).await;
    // What leaving the site does to the Solutions a Member posted.
    sqlx::query("UPDATE solutions SET posted_by = NULL")
        .execute(&pool)
        .await
        .unwrap();

    for key in &held {
        let removed = maintainer_removes(&site, key).await;

        assert_eq!(removed, PostNumber::solution(1));
    }
    assert_only_left(&site, &of_the_problem).await;
}

/// `site` with two **Images** on José's **Solution** and one on his **Problem**, and the key of
/// the **Problem's**.
async fn images_on_both(site: &Site, jose: &LoggedIn) -> String {
    add(site, jose).await;
    add(site, jose).await;
    add_to_the_problem(site, jose).await;
    let problem = send(&site.pool, Method::GET, "/api/v1/problems/2", None).await;
    problem.body["images"][0]["key"]
        .as_str()
        .unwrap()
        .to_owned()
}

/// Asserts that only the **Image** keyed `key` is left, in the table and in the store.
async fn assert_only_left(site: &Site, key: &str) {
    let left: Vec<String> = sqlx::query_scalar("SELECT key FROM problem_images")
        .fetch_all(&site.pool)
        .await
        .unwrap();
    assert_eq!(left, [key]);
    assert_eq!(
        stored_keys(site).await,
        [
            format!("images/{key}/1600.jpg"),
            format!("images/{key}/400.jpg")
        ]
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_poster_removing_a_solution_leaves_no_row_and_no_object_of_its_images(pool: PgPool) {
    let People { jose, .. } = joses_solution(&pool).await;
    let site = Site::new(&pool);
    let of_the_problem = images_on_both(&site, &jose).await;
    let of_the_solution = keys(&pool, &jose).await;

    let request = from_the_site(Method::POST, "/api/v1/solutions/1/remove")
        .header(header::COOKIE, &jose.cookie)
        .body(Body::empty())
        .unwrap();
    let removed = site.send_from(NODE_PEER, request).await;

    assert_sent_to(&removed, "/?aviso=solucion-eliminada");
    assert_only_left(&site, &of_the_problem).await;
    for key in &of_the_solution {
        assert_eq!(
            fetch(&site, key, Some(&jose.cookie)).await,
            StatusCode::NOT_FOUND
        );
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn solution_remove_leaves_no_row_and_no_object_of_its_images(pool: PgPool) {
    let People { jose, .. } = joses_solution(&pool).await;
    let site = Site::new(&pool);
    let of_the_problem = images_on_both(&site, &jose).await;

    let solution = SolutionToRemove::read("1", "spam").unwrap();
    let store = StoreAdapter::Memory(site.images.clone());
    remove_solution_by_number(&pool, &store, &solution)
        .await
        .unwrap();

    assert_only_left(&site, &of_the_problem).await;
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_hourly_cleanup_spares_the_pictures_of_both_kinds_and_deletes_one_no_row_points_at(
    pool: PgPool,
) {
    let People { jose, .. } = joses_solution(&pool).await;
    let site = Site::new(&pool);
    let of_the_problem = images_on_both(&site, &jose).await;
    let mut held = keys(&pool, &jose).await;
    held.push(of_the_problem);
    let store = StoreAdapter::Memory(site.images.clone());
    store
        .put("images/unheld/1600.jpg", b"jpeg".to_vec())
        .await
        .unwrap();
    site.images.let_time_pass(Duration::minutes(61));

    api::clean_up(&pool, &store, &common::block_list_key())
        .await
        .unwrap();

    let mut kept: Vec<String> = held
        .iter()
        .flat_map(|key| {
            [
                format!("images/{key}/1600.jpg"),
                format!("images/{key}/400.jpg"),
            ]
        })
        .collect();
    kept.sort();
    assert_eq!(stored_keys(&site).await, kept);
}
