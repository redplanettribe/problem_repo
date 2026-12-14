//! A **Member** editing a **Problem** they posted, on a freshly migrated Postgres per test: the
//! form route, where each outcome sends the browser, what the read of the **Problem** then
//! shows, its **Categories** and **Tags**, its edit date and last change. Time moves by
//! rewriting the timestamps; nothing sleeps. What an edit does to a Tag's own row is in
//! `tags.rs`.
//!
//! What an edit leaves in the logs is in `edit_logging.rs`.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use api::{MemberToBlock, block_by_username};
use axum::body::Body;
use axum::http::{Method, Request, StatusCode, header};
use serde_json::{Value, json};
use sqlx::PgPool;

use common::{
    LoggedIn, NODE_PEER, Site, TestResponse, from_the_site, hide_the_first, logged_in_member, send,
};

const FORM: &str = "application/x-www-form-urlencoded";

/// The title of the **Problem** each test edits, numbered 1.
const TITLE: &str = "Falta alumbrado en el parque";

/// Its description.
const DESCRIPTION: &str = "Desde marzo no hay luz.";

/// Its **Place**.
const PLACE: &str = "Parque de Chillogallo";

/// Its page, by the slug of [`TITLE`].
const PAGE: &str = "/problemas/1-falta-alumbrado-en-el-parque";

/// Its edit page.
const EDIT_PAGE: &str = "/problemas/1-falta-alumbrado-en-el-parque/editar";

/// The form that changes the title to `Baches en la calle Larga` and keeps the rest.
const RETITLED: &str = "title=Baches+en+la+calle+Larga&description=Desde+marzo+no+hay+luz.&place=Parque+de+Chillogallo&category=salud";

/// The form as the **Problem** numbered 1 is stored, filed under `salud` and with no **Tags**,
/// which the tests of Categories and Tags add to.
const AS_STORED: &str = "title=Falta+alumbrado+en+el+parque&description=Desde+marzo+no+hay+luz.&place=Parque+de+Chillogallo";

/// Where the browser is sent once [`RETITLED`] is saved.
const RETITLED_SAVED: &str = "/problemas/1-baches-en-la-calle-larga?aviso=editado";

/// Stores the next **Problem**, titled `title` with [`DESCRIPTION`] and [`PLACE`], filed under
/// `salud`, posted by `poster` (nobody when `None`) an hour ago.
async fn problem_titled(pool: &PgPool, poster: Option<&LoggedIn>, title: &str) {
    sqlx::query(
        "WITH problem AS (
             INSERT INTO problems (title, description, place, posted_by, created_at, updated_at)
             VALUES ($1, $2, $3, $4, now() - interval '1 hour', now() - interval '1 hour')
             RETURNING id)
         INSERT INTO problem_categories (problem_id, category_slug)
         SELECT id, 'salud' FROM problem",
    )
    .bind(title)
    .bind(DESCRIPTION)
    .bind(PLACE)
    .bind(poster.map(|poster| poster.member.id().as_uuid()))
    .execute(pool)
    .await
    .unwrap();
}

/// Ana, logged in, and the **Problem** numbered 1, titled [`TITLE`], posted by her an hour ago.
async fn ana_and_her_problem(pool: &PgPool) -> LoggedIn {
    let ana = logged_in_member(pool, "Ana").await;
    problem_titled(pool, Some(&ana), TITLE).await;
    ana
}

/// A browser on the site saving the edit form of the **Problem** at `number` with `body`, as
/// `cookie`'s Member, or as nobody.
fn saving(number: &str, body: &str, cookie: Option<&str>) -> Request<Body> {
    let mut request = from_the_site(Method::POST, &format!("/api/v1/problems/{number}/edit"))
        .header(header::CONTENT_TYPE, FORM);
    if let Some(cookie) = cookie {
        request = request.header(header::COOKIE, cookie);
    }
    request.body(Body::from(body.to_owned())).unwrap()
}

/// `member` saves the edit form of the **Problem** numbered 1 with `body`.
async fn edit(pool: &PgPool, member: &LoggedIn, body: &str) -> TestResponse {
    let request = saving("1", body, Some(&member.cookie));
    Site::new(pool).send_from(NODE_PEER, request).await
}

fn assert_sent_to(response: &TestResponse, location: &str) {
    assert_eq!(response.status, StatusCode::SEE_OTHER);
    assert_eq!(response.header(header::LOCATION), location);
}

/// The **Problem** numbered 1 as stored: its texts, edit date and both timestamps.
async fn stored(pool: &PgPool) -> Value {
    sqlx::query_scalar(
        "SELECT jsonb_build_object(
                    'title', title, 'description', description, 'place', place,
                    'edited_at', edited_at, 'created_at', created_at, 'updated_at', updated_at)
         FROM problems WHERE number = 1",
    )
    .fetch_one(pool)
    .await
    .unwrap()
}

/// Whether the **Problem** numbered 1 was marked edited within the last minute, and its last
/// change moved to that moment.
async fn edited_just_now(pool: &PgPool) -> bool {
    sqlx::query_scalar(
        "SELECT edited_at > now() - interval '1 minute' AND updated_at = edited_at
         FROM problems WHERE number = 1",
    )
    .fetch_one(pool)
    .await
    .unwrap()
}

/// The `updatedAt` of the **Problem** numbered 1 in the sitemap.
async fn sitemap_change(pool: &PgPool) -> Value {
    let sitemap = send(pool, Method::GET, "/api/v1/problems/sitemap", None).await;
    sitemap.body["problems"]
        .as_array()
        .unwrap()
        .iter()
        .find(|entry| entry["number"] == 1)
        .map(|entry| entry["updatedAt"].clone())
        .unwrap()
}

/// What `member` reads of the **Problem** numbered 1.
async fn read(pool: &PgPool, member: &LoggedIn) -> Value {
    let read = send(
        pool,
        Method::GET,
        "/api/v1/problems/1",
        Some(&member.cookie),
    )
    .await;
    assert_eq!(read.status, StatusCode::OK);
    read.body
}

// The poster saves.

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_poster_saves_and_is_sent_to_the_address_of_the_new_title_with_the_notice(
    pool: PgPool,
) {
    let ana = ana_and_her_problem(&pool).await;

    let response = edit(
        &pool,
        &ana,
        "title=++Baches+en+la+calle%09Larga+&description=Hay+baches.%0D%0A%0D%0A%0D%0AGrandes.&place=+Quito+&category=salud",
    )
    .await;

    assert_sent_to(&response, RETITLED_SAVED);
    let problem = read(&pool, &ana).await;
    assert_eq!(problem["title"], "Baches en la calle Larga");
    assert_eq!(problem["description"], "Hay baches.\n\nGrandes.");
    assert_eq!(problem["place"], "Quito");
    // The page at the old address redirects to the one the read's slug builds.
    assert_eq!(problem["slug"], "baches-en-la-calle-larga");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_problem_with_votes_is_edited_and_keeps_them(pool: PgPool) {
    let ana = ana_and_her_problem(&pool).await;
    let jose = logged_in_member(&pool, "José").await;
    let vote = from_the_site(Method::POST, "/api/v1/problems/1/vote")
        .header(header::CONTENT_TYPE, FORM)
        .header(header::COOKIE, &jose.cookie)
        .body(Body::from("desde="))
        .unwrap();
    Site::new(&pool).send_from(NODE_PEER, vote).await;

    let response = edit(&pool, &ana, RETITLED).await;

    assert_sent_to(&response, RETITLED_SAVED);
    assert_eq!(read(&pool, &ana).await["votes"], 1);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_saved_edit_sets_the_edit_date_and_moves_the_last_change_and_the_sitemaps_entry(
    pool: PgPool,
) {
    let ana = ana_and_her_problem(&pool).await;
    let before = stored(&pool).await;
    let sitemap_before = sitemap_change(&pool).await;

    edit(&pool, &ana, RETITLED).await;

    assert!(edited_just_now(&pool).await, "{}", stored(&pool).await);
    let after = stored(&pool).await;
    assert_eq!(after["created_at"], before["created_at"]);
    assert_ne!(sitemap_change(&pool).await, sitemap_before);
    let problem = read(&pool, &ana).await;
    assert_eq!(problem["updatedAt"], sitemap_change(&pool).await);
    assert_eq!(problem["editedAt"], problem["updatedAt"]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_problem_never_edited_is_read_with_no_edit_date(pool: PgPool) {
    let ana = ana_and_her_problem(&pool).await;

    assert_eq!(read(&pool, &ana).await["editedAt"], Value::Null);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_read_carries_the_date_of_the_last_edit(pool: PgPool) {
    let ana = ana_and_her_problem(&pool).await;
    sqlx::query(
        "UPDATE problems SET edited_at = '2027-01-03 10:15:00-05', updated_at = '2027-01-03 10:15:00-05'
         WHERE number = 1",
    )
    .execute(&pool)
    .await
    .unwrap();

    assert_eq!(read(&pool, &ana).await["editedAt"], "2027-01-03T15:15:00Z");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_save_that_changes_nothing_once_cleaned_is_answered_as_saved_and_writes_nothing(
    pool: PgPool,
) {
    let ana = ana_and_her_problem(&pool).await;
    let before = stored(&pool).await;
    let sitemap_before = sitemap_change(&pool).await;

    let response = edit(
        &pool,
        &ana,
        "title=+Falta++alumbrado+en+el+parque+&description=Desde+marzo+no+hay+luz.%0D%0A&place=Parque+de+Chillogallo&category=salud&tags=+",
    )
    .await;

    assert_sent_to(&response, &format!("{PAGE}?aviso=editado"));
    assert_eq!(stored(&pool).await, before);
    assert_eq!(before["edited_at"], Value::Null);
    assert_eq!(sitemap_change(&pool).await, sitemap_before);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_last_save_wins(pool: PgPool) {
    let ana = ana_and_her_problem(&pool).await;

    edit(&pool, &ana, RETITLED).await;
    let response = edit(
        &pool,
        &ana,
        "title=Sin+luz+en+el+parque&description=Desde+abril.&category=salud",
    )
    .await;

    assert_sent_to(&response, "/problemas/1-sin-luz-en-el-parque?aviso=editado");
    let problem = read(&pool, &ana).await;
    assert_eq!(problem["title"], "Sin luz en el parque");
    assert_eq!(problem["description"], "Desde abril.");
    assert_eq!(problem["place"], Value::Null);
}

// The Categories and the Tags.

/// The **Categories** and **Tags** of the **Problem** numbered 1, as `member` reads them.
async fn filed(pool: &PgPool, member: &LoggedIn) -> (Value, Value) {
    let problem = read(pool, member).await;
    (problem["categories"].clone(), problem["tags"].clone())
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn an_edit_that_changes_only_the_categories_is_saved_and_marked_edited(pool: PgPool) {
    let ana = ana_and_her_problem(&pool).await;

    let response = edit(
        &pool,
        &ana,
        &format!("{AS_STORED}&category=educacion&category=movilidad"),
    )
    .await;

    assert_sent_to(&response, &format!("{PAGE}?aviso=editado"));
    assert!(edited_just_now(&pool).await, "{}", stored(&pool).await);
    let (categories, _) = filed(&pool, &ana).await;
    assert_eq!(
        categories,
        json!([
            { "slug": "movilidad", "name": "Movilidad y transporte" },
            { "slug": "educacion", "name": "Educación" },
        ])
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn an_edit_that_changes_only_the_tags_is_saved_and_marked_edited(pool: PgPool) {
    let ana = ana_and_her_problem(&pool).await;

    let response = edit(
        &pool,
        &ana,
        &format!("{AS_STORED}&category=salud&tags=Parque%2C+Alumbrado+P%C3%BAblico"),
    )
    .await;

    assert_sent_to(&response, &format!("{PAGE}?aviso=editado"));
    assert!(edited_just_now(&pool).await, "{}", stored(&pool).await);
    let (_, tags) = filed(&pool, &ana).await;
    assert_eq!(tags, json!(["alumbrado público", "parque"]));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_same_categories_and_tags_in_another_order_or_spelling_write_nothing(pool: PgPool) {
    let ana = ana_and_her_problem(&pool).await;
    edit(
        &pool,
        &ana,
        &format!("{AS_STORED}&category=salud&category=educacion&tags=parque%2C+alumbrado"),
    )
    .await;
    // As if the first edit was a day ago, so a second mark would show.
    sqlx::query(
        "UPDATE problems SET edited_at = edited_at - interval '1 day',
                             updated_at = updated_at - interval '1 day'",
    )
    .execute(&pool)
    .await
    .unwrap();
    let before = stored(&pool).await;

    let response = edit(
        &pool,
        &ana,
        &format!("{AS_STORED}&category=educacion&category=salud&tags=ALUMBRADO%2CP%C3%A1rque"),
    )
    .await;

    assert_sent_to(&response, &format!("{PAGE}?aviso=editado"));
    assert_eq!(stored(&pool).await, before);
    let (categories, tags) = filed(&pool, &ana).await;
    assert_eq!(categories.as_array().unwrap().len(), 2);
    assert_eq!(tags, json!(["alumbrado", "parque"]));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn each_refusal_of_posting_lands_on_the_edit_page_with_its_code_and_stores_nothing(
    pool: PgPool,
) {
    let ana = ana_and_her_problem(&pool).await;
    let before = stored(&pool).await;
    let filed_before = filed(&pool, &ana).await;
    let cases = [
        (String::new(), "categoria"),
        ("&category=no-existe".to_owned(), "categoria"),
        (
            "&category=salud&category=educacion&category=basura&category=movilidad".to_owned(),
            "categorias-demasiadas",
        ),
        ("&category=otro&category=salud".to_owned(), "categoria-otro"),
        (
            "&category=salud&tags=uno%2Cdos%2Ctres%2Ccuatro%2Ccinco%2Cseis%2Csiete".to_owned(),
            "etiquetas-demasiadas",
        ),
        (
            "&category=salud&tags=parque%2C+%23Chillogallo".to_owned(),
            "etiqueta-forma&etiqueta=%23Chillogallo",
        ),
    ];
    for (fields, code) in cases {
        let response = edit(&pool, &ana, &format!("{AS_STORED}{fields}")).await;

        assert_sent_to(&response, &format!("{EDIT_PAGE}?error={code}"));
        assert_eq!(stored(&pool).await, before, "{code}");
        assert_eq!(filed(&pool, &ana).await, filed_before, "{code}");
    }
    assert_eq!(tag_rows(&pool).await, 0);
}

/// How many **Tags** have a row.
async fn tag_rows(pool: &PgPool) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM tags")
        .fetch_one(pool)
        .await
        .unwrap()
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_problem_from_before_categories_reads_with_none_and_its_edit_waits_for_one(pool: PgPool) {
    let ana = ana_and_her_problem(&pool).await;
    sqlx::query("DELETE FROM problem_categories")
        .execute(&pool)
        .await
        .unwrap();
    let before = stored(&pool).await;

    assert_eq!(filed(&pool, &ana).await, (json!([]), json!([])));
    let unchanged_text = edit(&pool, &ana, AS_STORED).await;
    let retitled = edit(
        &pool,
        &ana,
        "title=Baches+en+la+calle+Larga&description=Desde+marzo+no+hay+luz.",
    )
    .await;

    assert_sent_to(&unchanged_text, &format!("{EDIT_PAGE}?error=categoria"));
    assert_sent_to(&retitled, &format!("{EDIT_PAGE}?error=categoria"));
    assert_eq!(stored(&pool).await, before);

    let ticked = edit(&pool, &ana, &format!("{AS_STORED}&category=comunidad")).await;

    assert_sent_to(&ticked, &format!("{PAGE}?aviso=editado"));
    assert!(edited_just_now(&pool).await, "{}", stored(&pool).await);
    assert_eq!(
        filed(&pool, &ana).await.0,
        json!([{ "slug": "comunidad", "name": "Comunidad y cultura" }])
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn two_edits_at_once_leave_the_problem_as_one_of_them_within_the_limits(pool: PgPool) {
    let ana = ana_and_her_problem(&pool).await;
    let first = format!(
        "{AS_STORED}&category=salud&category=educacion&category=basura\
         &tags=uno%2Cdos%2Ctres%2Ccuatro%2Ccinco%2Cseis"
    );
    let second = format!(
        "{AS_STORED}&category=movilidad&category=seguridad&category=tramites\
         &tags=siete%2Cocho%2Cnueve%2Cdiez%2Conce%2Cdoce"
    );

    let (one, other) = tokio::join!(edit(&pool, &ana, &first), edit(&pool, &ana, &second));

    assert_eq!(one.status, StatusCode::SEE_OTHER);
    assert_eq!(other.status, StatusCode::SEE_OTHER);
    let (categories, tags) = filed(&pool, &ana).await;
    let slugs: Vec<&str> = categories
        .as_array()
        .unwrap()
        .iter()
        .map(|category| category["slug"].as_str().unwrap())
        .collect();
    let tags: Vec<&str> = tags
        .as_array()
        .unwrap()
        .iter()
        .map(|tag| tag.as_str().unwrap())
        .collect();
    let as_first = (
        vec!["basura", "salud", "educacion"],
        vec!["cinco", "cuatro", "dos", "seis", "tres", "uno"],
    );
    let as_second = (
        vec!["movilidad", "seguridad", "tramites"],
        vec!["diez", "doce", "nueve", "ocho", "once", "siete"],
    );
    assert!(
        (slugs.clone(), tags.clone()) == as_first || (slugs.clone(), tags.clone()) == as_second,
        "{slugs:?} {tags:?}"
    );
    // The Tags the first save put on and the second took off have no row left.
    assert_eq!(tag_rows(&pool).await, 6);
}

// Each refusal stores nothing.

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn nobody_logged_in_is_sent_to_log_in_and_nothing_changes(pool: PgPool) {
    ana_and_her_problem(&pool).await;
    let before = stored(&pool).await;

    let response = Site::new(&pool)
        .send_from(NODE_PEER, saving("1", RETITLED, None))
        .await;

    assert_sent_to(&response, "/entrar?destino=problema-1");
    assert_eq!(stored(&pool).await, before);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_member_on_an_older_privacy_notice_is_sent_to_accept_it_and_nothing_changes(
    pool: PgPool,
) {
    let ana = ana_and_her_problem(&pool).await;
    sqlx::query("UPDATE members SET consent_version = consent_version - 1")
        .execute(&pool)
        .await
        .unwrap();
    let before = stored(&pool).await;

    let response = edit(&pool, &ana, RETITLED).await;

    assert_sent_to(&response, "/privacidad/aceptar");
    assert_eq!(stored(&pool).await, before);
}

async fn block(pool: &PgPool, username: &str) {
    let block = MemberToBlock::read(username, "spam", None).unwrap();
    block_by_username(pool, &common::block_list_key(), &block)
        .await
        .unwrap();
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_blocked_member_is_sent_to_the_edit_page_named_as_stored_and_nothing_changes(
    pool: PgPool,
) {
    let ana = ana_and_her_problem(&pool).await;
    block(&pool, "ana").await;
    let before = stored(&pool).await;

    let response = edit(&pool, &ana, RETITLED).await;

    assert_sent_to(&response, &format!("{EDIT_PAGE}?error=bloqueado"));
    assert_eq!(stored(&pool).await, before);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_blocked_member_editing_a_problem_that_is_not_theirs_hears_about_the_block(pool: PgPool) {
    ana_and_her_problem(&pool).await;
    let jose = logged_in_member(&pool, "José").await;
    block(&pool, "José").await;
    let before = stored(&pool).await;

    let response = edit(&pool, &jose, RETITLED).await;

    // The block is checked before the Problem is looked for, so the edit page names it.
    assert_sent_to(&response, &format!("{EDIT_PAGE}?error=bloqueado"));
    assert_eq!(stored(&pool).await, before);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn each_broken_rule_sends_the_member_to_the_edit_page_with_the_posting_forms_code(
    pool: PgPool,
) {
    let ana = ana_and_her_problem(&pool).await;
    let before = stored(&pool).await;
    let long_title = "a".repeat(121);
    let long_description = "a".repeat(5_001);
    let long_place = "a".repeat(81);
    let cases = [
        ("title=+&description=Algo.".to_owned(), "titulo"),
        (
            format!("title={long_title}&description=Algo."),
            "titulo-largo",
        ),
        ("title=Algo&description=%0A+%0A".to_owned(), "descripcion"),
        (
            format!("title=Algo&description={long_description}"),
            "descripcion-larga",
        ),
        (
            format!("title=Algo&description=Algo.&place={long_place}"),
            "lugar-largo",
        ),
        ("description=Algo.".to_owned(), "titulo"),
    ];
    for (body, code) in cases {
        let response = edit(&pool, &ana, &body).await;

        assert_sent_to(&response, &format!("{EDIT_PAGE}?error={code}"));
        assert_eq!(stored(&pool).await, before, "{code}");
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn an_edit_making_the_problem_another_the_member_posted_names_that_one_and_changes_nothing(
    pool: PgPool,
) {
    let ana = ana_and_her_problem(&pool).await;
    problem_titled(&pool, Some(&ana), "Baches en la calle Larga").await;
    let before = stored(&pool).await;

    // The Place differs, and is not compared.
    let response = edit(
        &pool,
        &ana,
        "title=Baches+en+la+calle+Larga&description=Desde+marzo+no+hay+luz.&place=Quito&category=salud",
    )
    .await;

    assert_sent_to(&response, &format!("{EDIT_PAGE}?error=duplicado&numero=2"));
    assert_eq!(stored(&pool).await, before);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_same_text_another_member_posted_is_no_duplicate(pool: PgPool) {
    let ana = ana_and_her_problem(&pool).await;
    let jose = logged_in_member(&pool, "José").await;
    problem_titled(&pool, Some(&jose), "Baches en la calle Larga").await;

    let response = edit(&pool, &ana, RETITLED).await;

    assert_sent_to(&response, RETITLED_SAVED);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_poster_of_a_hidden_problem_is_sent_to_its_page_and_nothing_changes(pool: PgPool) {
    let ana = ana_and_her_problem(&pool).await;
    hide_the_first(&pool).await;
    let before = stored(&pool).await;

    // A blank title too: that it is Hidden answers first.
    let response = edit(&pool, &ana, "title=&description=Algo.").await;

    assert_sent_to(&response, &format!("{PAGE}?error=edicion-oculto"));
    assert_eq!(stored(&pool).await, before);
}

// Nobody but the poster edits.

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn another_member_is_sent_to_the_bare_address_and_nothing_changes(pool: PgPool) {
    ana_and_her_problem(&pool).await;
    let jose = logged_in_member(&pool, "José").await;
    let before = stored(&pool).await;

    let response = edit(&pool, &jose, RETITLED).await;

    assert_sent_to(&response, "/problemas/1");
    assert_eq!(stored(&pool).await, before);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_problem_posted_by_nobody_is_no_problem_to_a_member(pool: PgPool) {
    problem_titled(&pool, None, TITLE).await;
    let jose = logged_in_member(&pool, "José").await;
    let before = stored(&pool).await;

    let response = edit(&pool, &jose, RETITLED).await;

    assert_sent_to(&response, "/problemas/1");
    assert_eq!(stored(&pool).await, before);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_number_no_problem_has_sends_the_member_to_the_bare_address(pool: PgPool) {
    let ana = ana_and_her_problem(&pool).await;

    let request = saving("2", RETITLED, Some(&ana.cookie));
    let response = Site::new(&pool).send_from(NODE_PEER, request).await;

    assert_sent_to(&response, "/problemas/2");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn an_edit_from_another_origin_is_refused_and_nothing_changes(pool: PgPool) {
    let ana = ana_and_her_problem(&pool).await;
    let before = stored(&pool).await;
    let request = Request::builder()
        .method(Method::POST)
        .uri("/api/v1/problems/1/edit")
        .header("sec-fetch-site", "cross-site")
        .header(header::CONTENT_TYPE, FORM)
        .header(header::COOKIE, &ana.cookie)
        .body(Body::from(RETITLED))
        .unwrap();

    let response = Site::new(&pool).send_from(NODE_PEER, request).await;

    assert_eq!(response.status, StatusCode::FORBIDDEN);
    assert_eq!(stored(&pool).await, before);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_number_that_is_not_a_number_is_a_plain_404(pool: PgPool) {
    let ana = ana_and_her_problem(&pool).await;
    let before = stored(&pool).await;

    for number in ["uno", "01", "-1", "1-falta-alumbrado"] {
        let request = saving(number, RETITLED, Some(&ana.cookie));
        let response = Site::new(&pool).send_from(NODE_PEER, request).await;

        assert_eq!(response.status, StatusCode::NOT_FOUND, "{number}");
    }
    assert_eq!(stored(&pool).await, before);
}

// What is not an edit.

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_vote_a_hide_and_an_unhide_leave_the_edit_date_and_the_last_change_alone(pool: PgPool) {
    ana_and_her_problem(&pool).await;
    let jose = logged_in_member(&pool, "José").await;
    let before = stored(&pool).await;

    let vote = from_the_site(Method::POST, "/api/v1/problems/1/vote")
        .header(header::CONTENT_TYPE, FORM)
        .header(header::COOKIE, &jose.cookie)
        .body(Body::from("desde="))
        .unwrap();
    let voted = Site::new(&pool).send_from(NODE_PEER, vote).await;
    assert_eq!(voted.status, StatusCode::SEE_OTHER);
    let after_the_vote = stored(&pool).await;
    hide_the_first(&pool).await;
    let after_the_hide = stored(&pool).await;
    api::unhide_problem_by_number(&pool, 1).await.unwrap();

    for after in [after_the_vote, after_the_hide, stored(&pool).await] {
        assert_eq!(after, before);
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn an_edit_counts_toward_no_posting_cap(pool: PgPool) {
    let ana = ana_and_her_problem(&pool).await;
    edit(&pool, &ana, RETITLED).await;
    edit(
        &pool,
        &ana,
        "title=Sin+luz&description=Desde+abril.&category=salud",
    )
    .await;

    let state = send(
        &pool,
        Method::GET,
        "/api/v1/problems/posting",
        Some(&ana.cookie),
    )
    .await;
    let request = from_the_site(Method::POST, "/api/v1/problems")
        .header(header::CONTENT_TYPE, FORM)
        .header(header::COOKIE, &ana.cookie)
        .body(Body::from(
            "title=Basura+en+la+esquina&description=Cada+lunes.&category=salud",
        ))
        .unwrap();
    let posted = Site::new(&pool).send_from(NODE_PEER, request).await;

    // One Problem in her first day, posted an hour ago: one more fits, and the minute is free.
    assert_eq!(state.body["refusal"], Value::Null, "{}", state.body);
    assert_sent_to(&posted, "/problemas/2-basura-en-la-esquina?aviso=publicado");
}
