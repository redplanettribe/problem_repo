//! A **Member** setting and removing their **Avatar**, on a freshly migrated Postgres per test
//! with the memory store: the two routes `/perfil` posts to, where each outcome sends the
//! browser, what the store then holds, the address an **Avatar** is fetched from, and the
//! **Public page's** read and the **Member's** own; and a maintainer removing one with
//! `backend member remove-avatar`.
//!
//! What an upload of an **Avatar** leaves in the logs is in `avatar_logging.rs`.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use api::{
    EmailToOperator, MemberCommandError, MemberToBlock, StoreAdapter, block_by_username,
    leave_by_username, remove_avatar_by_username,
};
use axum::body::{Body, Bytes};
use axum::http::{Method, Request, StatusCode, header};
use domain::images::application::ObjectStore;
use domain::members::MemberId;
use http_body_util::{BodyExt, Channel};
use serde_json::{Value, json};
use sqlx::PgPool;

use common::{
    LoggedIn, NODE_PEER, Site, TestResponse, avatar_form, from_the_site, logged_in_member,
    multipart_type, picture,
};

/// Where the browser is sent once an **Avatar** is set.
const SAVED: &str = "/perfil?aviso=foto-guardada";

/// A PNG, which the **Avatar** is cut from.
const PNG: &str = "transparent.png";

/// A browser on the site sending the form that sets the **Avatar**, with `body`, as `cookie`'s
/// Member, or as nobody.
fn setting(body: Body, cookie: Option<&str>) -> Request<Body> {
    let mut request = from_the_site(Method::POST, "/api/v1/me/avatar")
        .header(header::CONTENT_TYPE, multipart_type());
    if let Some(cookie) = cookie {
        request = request.header(header::COOKIE, cookie);
    }
    request.body(body).unwrap()
}

/// `cookie`'s Member, or nobody, sends `body` as the form that sets the **Avatar**.
async fn upload(site: &Site, cookie: Option<&str>, body: Vec<u8>) -> TestResponse {
    site.send_from(NODE_PEER, setting(Body::from(body), cookie))
        .await
}

/// `member` sets the file `name` of `tests/pictures/` as their **Avatar**.
async fn set(site: &Site, member: &LoggedIn, name: &str) -> TestResponse {
    let body = avatar_form("IMG_0001.jpg", &picture(name));
    upload(site, Some(&member.cookie), body).await
}

/// `member` presses "Quitar la foto".
async fn remove(site: &Site, member: &LoggedIn) -> TestResponse {
    send(
        site,
        Method::POST,
        "/api/v1/me/avatar/remove",
        Some(&member.cookie),
    )
    .await
}

/// Sends a request with no body to `site`, as `cookie`'s Member or as nobody.
async fn send(site: &Site, method: Method, uri: &str, cookie: Option<&str>) -> TestResponse {
    let mut request = from_the_site(method, uri);
    if let Some(cookie) = cookie {
        request = request.header(header::COOKIE, cookie);
    }
    site.send_from(NODE_PEER, request.body(Body::empty()).unwrap())
        .await
}

/// The **Member's** own read, as they ask it.
async fn me(site: &Site, member: &LoggedIn) -> Value {
    let response = send(site, Method::GET, "/api/v1/me", Some(&member.cookie)).await;
    assert_eq!(response.status, StatusCode::OK);
    response.body
}

/// The **Public page** of `username`, as nobody logged in reads it.
async fn public_page(site: &Site, username: &str) -> Value {
    let uri = format!("/api/v1/members/{username}/problems");
    let response = send(site, Method::GET, &uri, None).await;
    assert_eq!(response.status, StatusCode::OK);
    response.body
}

/// The key of `member`'s **Avatar** as their own read names it, which the test expects there.
async fn avatar_key(site: &Site, member: &LoggedIn) -> String {
    me(site, member).await["avatarKey"]
        .as_str()
        .expect("an Avatar")
        .to_owned()
}

/// The address of the **Avatar** keyed `key`, fetched by nobody logged in.
async fn fetch(site: &Site, key: &str) -> TestResponse {
    send(
        site,
        Method::GET,
        &format!("/api/v1/avatars/{key}.jpg"),
        None,
    )
    .await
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

/// How many changes of **Avatar** the upload log holds.
async fn avatar_uploads(pool: &PgPool) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM picture_uploads WHERE kind = 'avatar'")
        .fetch_one(pool)
        .await
        .unwrap()
}

fn object(key: &str) -> String {
    format!("avatars/{key}.jpg")
}

/// Asserts that `response` sends the browser to `location`.
fn assert_sent_to(response: &TestResponse, location: &str) {
    assert_eq!(response.status, StatusCode::SEE_OTHER);
    assert_eq!(response.header(header::LOCATION), location);
}

async fn block(pool: &PgPool, username: &str) {
    let block = MemberToBlock::read(username, "spam", None).unwrap();
    block_by_username(pool, &common::block_list_key(), &block)
        .await
        .unwrap();
}

/// Moves every **Member's** consent to the **Privacy notice** before the one in force.
async fn consent_to_the_older_notice(pool: &PgPool) {
    sqlx::query("UPDATE members SET consent_version = $1")
        .bind(i64::from(api::CONSENT_VERSION) - 1)
        .execute(pool)
        .await
        .unwrap();
}

/// Logs `count` uploads of `kind` by **Members** who left, 30 minutes ago.
async fn uploads_by_members_who_left(pool: &PgPool, kind: &str, count: i32) {
    sqlx::query(
        "INSERT INTO picture_uploads (kind, member_id, uploaded_at)
         SELECT $1, NULL, now() - interval '30 minutes' FROM generate_series(1, $2)",
    )
    .bind(kind)
    .bind(count)
    .execute(pool)
    .await
    .unwrap();
}

// Setting, and what the reads and the address then show.

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_set_avatar_is_on_both_reads_and_its_address_serves_it_with_the_picture_headers(
    pool: PgPool,
) {
    let ana = logged_in_member(&pool, "Ana").await;
    let site = Site::new(&pool);

    let response = set(&site, &ana, PNG).await;

    assert_sent_to(&response, SAVED);
    let key = avatar_key(&site, &ana).await;
    assert_eq!(public_page(&site, "ana").await["avatarKey"], key);
    assert_eq!(stored_keys(&site).await, [object(&key)]);
    let served = fetch(&site, &key).await;
    assert_eq!(served.status, StatusCode::OK);
    assert_eq!(served.header(header::CONTENT_TYPE), "image/jpeg");
    assert_eq!(served.header(header::X_CONTENT_TYPE_OPTIONS), "nosniff");
    assert_eq!(
        served.header(header::CONTENT_SECURITY_POLICY),
        "default-src 'none'; sandbox"
    );
    assert_eq!(served.header(header::CACHE_CONTROL), "private, no-cache");
    assert_eq!(served.header(header::ETAG), format!("\"{key}-256\""));
    let stored = StoreAdapter::Memory(site.images.clone())
        .get(&object(&key))
        .await
        .unwrap();
    assert_eq!(Some(served.bytes.to_vec()), stored);
    assert_eq!(served.bytes[..2], [0xFF, 0xD8], "a JPEG");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_member_without_an_avatar_has_none_on_either_read(pool: PgPool) {
    let ana = logged_in_member(&pool, "Ana").await;
    let site = Site::new(&pool);

    assert_eq!(me(&site, &ana).await["avatarKey"], Value::Null);
    assert_eq!(public_page(&site, "Ana").await["avatarKey"], Value::Null);
    assert_eq!(
        me(&site, &ana).await["avatarSetting"],
        json!({ "refusal": null, "wait": null })
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_held_copy_is_answered_304_and_another_key_404(pool: PgPool) {
    let ana = logged_in_member(&pool, "Ana").await;
    let site = Site::new(&pool);
    set(&site, &ana, PNG).await;
    let key = avatar_key(&site, &ana).await;
    let held = format!("\"{key}-256\"");

    let request = from_the_site(Method::GET, &format!("/api/v1/avatars/{key}.jpg"))
        .header(header::IF_NONE_MATCH, &held)
        .body(Body::empty())
        .unwrap();
    let not_modified = site.send_from(NODE_PEER, request).await;

    assert_eq!(not_modified.status, StatusCode::NOT_MODIFIED);
    assert_eq!(not_modified.header(header::ETAG), held);
    assert!(not_modified.bytes.is_empty());
    let nobodys = "0123456789abcdef0123456789abcdef";
    assert_eq!(fetch(&site, nobodys).await.status, StatusCode::NOT_FOUND);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn an_address_that_names_no_key_is_a_404(pool: PgPool) {
    let site = Site::new(&pool);

    for address in [
        "/api/v1/avatars/0123456789ABCDEF0123456789ABCDEF.jpg",
        "/api/v1/avatars/0123456789abcdef0123456789abcdef",
        "/api/v1/avatars/0123456789abcdef0123456789abcdef.png",
        "/api/v1/avatars/..%2Fimages.jpg",
        "/api/v1/avatars/.jpg",
    ] {
        let response = send(&site, Method::GET, address, None).await;

        assert_eq!(response.status, StatusCode::NOT_FOUND, "{address}");
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn setting_another_replaces_it_and_the_old_address_and_object_are_gone(pool: PgPool) {
    let ana = logged_in_member(&pool, "Ana").await;
    let site = Site::new(&pool);
    set(&site, &ana, PNG).await;
    let old = avatar_key(&site, &ana).await;

    let response = set(&site, &ana, "small.webp").await;

    assert_sent_to(&response, SAVED);
    let new = avatar_key(&site, &ana).await;
    assert_ne!(new, old);
    assert_eq!(public_page(&site, "Ana").await["avatarKey"], new);
    assert_eq!(fetch(&site, &old).await.status, StatusCode::NOT_FOUND);
    assert_eq!(fetch(&site, &new).await.status, StatusCode::OK);
    assert_eq!(stored_keys(&site).await, [object(&new)]);
}

// Removing.

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn after_removing_it_both_reads_carry_nothing_and_its_address_is_a_404(pool: PgPool) {
    let ana = logged_in_member(&pool, "Ana").await;
    let site = Site::new(&pool);
    set(&site, &ana, PNG).await;
    let key = avatar_key(&site, &ana).await;

    let response = remove(&site, &ana).await;

    assert_sent_to(&response, "/perfil");
    assert_eq!(me(&site, &ana).await["avatarKey"], Value::Null);
    assert_eq!(public_page(&site, "Ana").await["avatarKey"], Value::Null);
    assert_eq!(fetch(&site, &key).await.status, StatusCode::NOT_FOUND);
    assert_eq!(stored_keys(&site).await, Vec::<String>::new());
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn removing_with_none_to_remove_lands_on_perfil_and_touches_nobody_elses(pool: PgPool) {
    let ana = logged_in_member(&pool, "Ana").await;
    let beto = logged_in_member(&pool, "Beto").await;
    let site = Site::new(&pool);
    set(&site, &beto, PNG).await;

    let response = remove(&site, &ana).await;

    assert_sent_to(&response, "/perfil");
    let betos = avatar_key(&site, &beto).await;
    assert_eq!(fetch(&site, &betos).await.status, StatusCode::OK);
}

/// What `backend member remove-avatar --username <username>` runs, with `site`'s store.
async fn maintainer_removes(site: &Site, username: &str) -> Result<MemberId, MemberCommandError> {
    let store = StoreAdapter::Memory(site.images.clone());
    remove_avatar_by_username(&site.pool, &store, &common::block_list_key(), username).await
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn after_a_maintainer_removes_it_the_public_page_carries_none_and_its_address_is_a_404(
    pool: PgPool,
) {
    let ana = logged_in_member(&pool, "Ana").await;
    let beto = logged_in_member(&pool, "Beto").await;
    let site = Site::new(&pool);
    set(&site, &ana, PNG).await;
    set(&site, &beto, PNG).await;
    let anas = avatar_key(&site, &ana).await;
    let betos = avatar_key(&site, &beto).await;

    let removed = maintainer_removes(&site, "ana").await;

    assert_eq!(removed, Ok(ana.member.id()));
    assert_eq!(public_page(&site, "Ana").await["avatarKey"], Value::Null);
    assert_eq!(me(&site, &ana).await["avatarKey"], Value::Null);
    assert_eq!(fetch(&site, &anas).await.status, StatusCode::NOT_FOUND);
    assert_eq!(fetch(&site, &betos).await.status, StatusCode::OK);
    assert_eq!(stored_keys(&site).await, [object(&betos)]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_maintainer_removes_a_blocked_members_avatar(pool: PgPool) {
    let ana = logged_in_member(&pool, "Ana").await;
    let site = Site::new(&pool);
    set(&site, &ana, PNG).await;
    block(&pool, "Ana").await;

    let removed = maintainer_removes(&site, "Ana").await;

    assert_eq!(removed, Ok(ana.member.id()));
    assert_eq!(stored_keys(&site).await, Vec::<String>::new());
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_username_nobody_has_or_a_member_with_no_avatar_is_refused_and_nothing_changes(
    pool: PgPool,
) {
    let ana = logged_in_member(&pool, "Ana").await;
    logged_in_member(&pool, "Beto").await;
    let site = Site::new(&pool);
    set(&site, &ana, PNG).await;
    let anas = avatar_key(&site, &ana).await;

    assert_eq!(
        maintainer_removes(&site, "Carla").await,
        Err(MemberCommandError::NoMember)
    );
    assert_eq!(
        maintainer_removes(&site, "Beto").await,
        Err(MemberCommandError::NoAvatar)
    );
    assert_eq!(avatar_key(&site, &ana).await, anas);
    assert_eq!(stored_keys(&site).await, [object(&anas)]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn nobody_logged_in_is_sent_to_log_in_and_nothing_changes(pool: PgPool) {
    logged_in_member(&pool, "Ana").await;
    let site = Site::new(&pool);

    let setting = upload(&site, None, avatar_form("foto.jpg", &picture(PNG))).await;
    let removing = send(&site, Method::POST, "/api/v1/me/avatar/remove", None).await;

    assert_sent_to(&setting, "/entrar");
    assert_sent_to(&removing, "/entrar");
    assert_eq!(stored_keys(&site).await, Vec::<String>::new());
    assert_eq!(avatar_uploads(&pool).await, 0);
}

// A block, and consent.

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_blocked_member_keeps_their_avatar_cannot_set_one_and_can_remove_it(pool: PgPool) {
    let ana = logged_in_member(&pool, "Ana").await;
    let site = Site::new(&pool);
    set(&site, &ana, PNG).await;
    let key = avatar_key(&site, &ana).await;

    block(&pool, "Ana").await;

    assert_eq!(fetch(&site, &key).await.status, StatusCode::OK);
    assert_eq!(
        me(&site, &ana).await["avatarSetting"],
        json!({ "refusal": "blocked", "wait": null })
    );
    let setting = set(&site, &ana, "small.webp").await;
    assert_sent_to(&setting, "/perfil?error=bloqueado");
    assert_eq!(avatar_key(&site, &ana).await, key);
    assert_eq!(stored_keys(&site).await, [object(&key)]);
    assert_eq!(avatar_uploads(&pool).await, 1);

    let removing = remove(&site, &ana).await;
    assert_sent_to(&removing, "/perfil");
    assert_eq!(fetch(&site, &key).await.status, StatusCode::NOT_FOUND);
    assert_eq!(stored_keys(&site).await, Vec::<String>::new());
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_member_whose_consent_is_to_an_older_notice_is_asked_again_and_sets_nothing(
    pool: PgPool,
) {
    let ana = logged_in_member(&pool, "Ana").await;
    let site = Site::new(&pool);
    consent_to_the_older_notice(&pool).await;

    let response = set(&site, &ana, PNG).await;

    assert_sent_to(&response, "/privacidad/aceptar");
    assert_eq!(me(&site, &ana).await["avatarKey"], Value::Null);
    assert_eq!(stored_keys(&site).await, Vec::<String>::new());
}

// What the cleaner refuses.

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn each_refused_file_lands_on_perfil_with_its_code_and_keeps_nothing(pool: PgPool) {
    let ana = logged_in_member(&pool, "Ana").await;
    let site = Site::new(&pool);
    let mut cut = avatar_form("foto.jpg", &picture(PNG));
    cut.truncate(cut.len() - 1000);

    let cases = [
        (
            avatar_form("foto.jpg", &picture("not-a-picture.jpg")),
            "ilegible",
        ),
        (avatar_form("foto.gif", &picture("picture.gif")), "ilegible"),
        (
            avatar_form("foto.png", &picture("over-50-megapixels.png")),
            "pesada",
        ),
        (cut, "pesada"),
    ];
    for (body, code) in cases {
        let response = upload(&site, Some(&ana.cookie), body).await;

        assert_sent_to(&response, &format!("/perfil?error={code}"));
    }
    assert_eq!(me(&site, &ana).await["avatarKey"], Value::Null);
    assert_eq!(stored_keys(&site).await, Vec::<String>::new());
    assert_eq!(avatar_uploads(&pool).await, 0);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_form_with_no_file_is_a_bad_request(pool: PgPool) {
    let ana = logged_in_member(&pool, "Ana").await;
    let site = Site::new(&pool);
    let body = format!("--{b}--\r\n", b = common::BOUNDARY);

    let response = upload(&site, Some(&ana.cookie), body.into_bytes()).await;

    assert_eq!(response.status, StatusCode::BAD_REQUEST);
}

// The caps.

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_third_change_of_a_day_is_set_the_fourth_refused_and_a_refused_file_counts_nothing(
    pool: PgPool,
) {
    let ana = logged_in_member(&pool, "Ana").await;
    let site = Site::new(&pool);

    for _ in 0..2 {
        assert_sent_to(&set(&site, &ana, "small.webp").await, SAVED);
    }
    let refused = set(&site, &ana, "not-a-picture.jpg").await;
    let third = set(&site, &ana, "small.webp").await;
    let kept = avatar_key(&site, &ana).await;
    let fourth = set(&site, &ana, "small.webp").await;

    assert_sent_to(&refused, "/perfil?error=ilegible");
    assert_sent_to(&third, SAVED);
    assert_sent_to(&fourth, "/perfil?error=limite-diario&horas=24");
    assert_eq!(avatar_key(&site, &ana).await, kept);
    assert_eq!(stored_keys(&site).await, [object(&kept)]);
    assert_eq!(avatar_uploads(&pool).await, 3);
    assert_eq!(
        me(&site, &ana).await["avatarSetting"],
        json!({ "refusal": "perDay", "wait": { "hours": 24 } })
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_removed_avatar_still_counts_toward_the_day(pool: PgPool) {
    let ana = logged_in_member(&pool, "Ana").await;
    let site = Site::new(&pool);
    for _ in 0..3 {
        set(&site, &ana, "small.webp").await;
        remove(&site, &ana).await;
    }

    let fourth = set(&site, &ana, "small.webp").await;

    assert_sent_to(&fourth, "/perfil?error=limite-diario&horas=24");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_members_images_do_not_count_toward_their_avatar_changes(pool: PgPool) {
    let ana = logged_in_member(&pool, "Ana").await;
    sqlx::query(
        "INSERT INTO picture_uploads (kind, member_id, uploaded_at)
         SELECT 'image', $1, now() - interval '1 hour' FROM generate_series(1, 3)",
    )
    .bind(ana.member.id().as_uuid())
    .execute(&pool)
    .await
    .unwrap();
    let site = Site::new(&pool);

    assert_sent_to(&set(&site, &ana, "small.webp").await, SAVED);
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

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn an_avatar_counts_toward_the_sites_caps_and_the_one_that_fills_one_tells_the_operator(
    pool: PgPool,
) {
    let ana = logged_in_member(&pool, "Ana").await;
    let beto = logged_in_member(&pool, "Beto").await;
    uploads_by_members_who_left(&pool, "image", 99).await;
    let site = Site::new(&pool);

    let filling = set(&site, &ana, "small.webp").await;
    let next = set(&site, &beto, "small.webp").await;

    assert_sent_to(&filling, SAVED);
    assert_sent_to(&next, "/perfil?error=limite-sitio");
    assert_eq!(site.emails.sent_to_operator(), [hourly_upload_cap_filled()]);
    assert_eq!(me(&site, &beto).await["avatarKey"], Value::Null);
    assert_eq!(
        me(&site, &beto).await["avatarSetting"],
        json!({ "refusal": "siteWide", "wait": null })
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn avatar_changes_fill_the_sites_cap_for_images_too(pool: PgPool) {
    let ana = logged_in_member(&pool, "Ana").await;
    uploads_by_members_who_left(&pool, "avatar", 99).await;
    sqlx::query(
        "INSERT INTO problems (title, description, posted_by)
         VALUES ('Falta alumbrado en el parque', 'Desde marzo no hay luz.', $1)",
    )
    .bind(ana.member.id().as_uuid())
    .execute(&pool)
    .await
    .unwrap();
    let site = Site::new(&pool);
    set(&site, &ana, "small.webp").await;

    let request = from_the_site(Method::POST, "/api/v1/problems/1/images")
        .header(header::CONTENT_TYPE, multipart_type())
        .header(header::COOKIE, &ana.cookie)
        .body(Body::from(common::image_form(
            "",
            "foto.webp",
            &picture("small.webp"),
        )))
        .unwrap();
    let image = site.send_from(NODE_PEER, request).await;

    assert_sent_to(
        &image,
        "/problemas/1-falta-alumbrado-en-el-parque/foto?error=limite-sitio",
    );
}

// Leaving the site.

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn after_a_member_leaves_their_avatars_address_is_a_404_and_the_store_holds_nothing(
    pool: PgPool,
) {
    let ana = logged_in_member(&pool, "Ana").await;
    let beto = logged_in_member(&pool, "Beto").await;
    let site = Site::new(&pool);
    set(&site, &ana, PNG).await;
    set(&site, &beto, PNG).await;
    let anas = avatar_key(&site, &ana).await;
    let betos = avatar_key(&site, &beto).await;

    let left = send(&site, Method::POST, "/api/v1/me/leave", Some(&ana.cookie)).await;

    assert_sent_to(&left, "/?aviso=despedida");
    assert_eq!(fetch(&site, &anas).await.status, StatusCode::NOT_FOUND);
    assert_eq!(stored_keys(&site).await, [object(&betos)]);
    assert_eq!(fetch(&site, &betos).await.status, StatusCode::OK);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_member_the_operator_makes_leave_loses_their_avatar_too(pool: PgPool) {
    let ana = logged_in_member(&pool, "Ana").await;
    let site = Site::new(&pool);
    set(&site, &ana, PNG).await;
    let key = avatar_key(&site, &ana).await;

    let store = StoreAdapter::Memory(site.images.clone());
    let left = leave_by_username(&pool, &store, &common::block_list_key(), "ana")
        .await
        .unwrap();

    assert_eq!(left, Some(ana.member.id()));
    assert_eq!(fetch(&site, &key).await.status, StatusCode::NOT_FOUND);
    assert_eq!(stored_keys(&site).await, Vec::<String>::new());
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_changes_of_a_member_who_left_still_count_toward_the_sites_caps(pool: PgPool) {
    let ana = logged_in_member(&pool, "Ana").await;
    let site = Site::new(&pool);
    set(&site, &ana, PNG).await;

    send(&site, Method::POST, "/api/v1/me/leave", Some(&ana.cookie)).await;

    let kept: (i64, i64) = sqlx::query_as(
        "SELECT count(*), count(member_id) FROM picture_uploads WHERE kind = 'avatar'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(kept, (1, 0));
}

// The whole body is read before anything is refused, or Node answers its bare 500 in place of
// the 303 (spec #281, "What is accepted").

/// Sends `body` as the form that sets the **Avatar**, as `cookie`'s Member or nobody, in pieces
/// of 4 KiB, and answers the response and how many of the body's bytes the route read.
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
        .send_from(NODE_PEER, setting(Body::new(body), cookie))
        .await;
    (response, read.load(Ordering::SeqCst))
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn every_refusal_lands_on_its_page_with_the_whole_body_read(pool: PgPool) {
    let ana = logged_in_member(&pool, "Ana").await;
    let beto = logged_in_member(&pool, "Beto").await;
    let carla = logged_in_member(&pool, "Carla").await;
    block(&pool, "Beto").await;
    sqlx::query("UPDATE members SET consent_version = $1 WHERE id = $2")
        .bind(i64::from(api::CONSENT_VERSION) - 1)
        .bind(carla.member.id().as_uuid())
        .execute(&pool)
        .await
        .unwrap();
    let site = Site::new(&pool);
    let picture_body = avatar_form("foto.png", &picture(PNG));
    let unreadable = avatar_form("foto.jpg", &picture("not-a-picture.jpg"));

    let cases = [
        (None, &picture_body, "/entrar"),
        (Some(&beto.cookie), &picture_body, "/perfil?error=bloqueado"),
        (Some(&carla.cookie), &picture_body, "/privacidad/aceptar"),
        (Some(&ana.cookie), &unreadable, "/perfil?error=ilegible"),
    ];
    for (cookie, body, location) in cases {
        let (response, read) =
            upload_in_pieces(&site, cookie.map(String::as_str), body.clone()).await;

        assert_sent_to(&response, location);
        assert_eq!(read, body.len(), "{location}");
    }
}
