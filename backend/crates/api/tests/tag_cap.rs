//! The cap on new **Tags** a **Member** creates (spec #311, "Creating a Tag, and the cap"), on
//! a freshly migrated Postgres per test: 20 a rolling day, on posting and on editing, counted
//! from the log of Tags created, which holds who and when and never the Tag; and the hourly
//! cleanup's two steps, pruning that log and deleting the Tags no **Problem** carries. A Member
//! leaving takes their rows of the log: `leave.rs`. Two posts at once creating the same Tag log
//! it once: `tags.rs`.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use axum::body::Body;
use axum::http::{Method, StatusCode, header};
use sqlx::PgPool;
use time::OffsetDateTime;
use uuid::Uuid;

use common::{
    LoggedIn, NODE_PEER, Site, TestResponse, edit_problem_as, from_the_site, hide_the_first,
    logged_in_member, post_problem_as,
};

/// A Problem's text and Category, which every form here adds its Tags to.
const FILED: &str = "title=Falta+alumbrado+en+el+parque\
                     &description=Desde+marzo+no+hay+luz.\
                     &category=seguridad";

/// Another Problem's text and Category.
const ANOTHER: &str = "title=Sin+buses+de+noche&description=Nada.&category=movilidad";

/// The page of the first Problem posted, which says it was posted.
const FIRST_PAGE: &str = "/problemas/1-falta-alumbrado-en-el-parque?aviso=publicado";

fn tagged(form: &str, tags: &str) -> String {
    format!("{form}&tags={tags}")
}

/// `prefix1, prefix2, ...` up to `count`, as the form's field writes them.
fn new_tags(prefix: &str, count: usize) -> String {
    (1..=count)
        .map(|n| format!("{prefix}{n}"))
        .collect::<Vec<_>>()
        .join("%2C+")
}

fn assert_sent_to(response: &TestResponse, location: &str) {
    assert_eq!(response.status, StatusCode::SEE_OTHER);
    assert_eq!(response.header(header::LOCATION), location);
}

async fn count(pool: &PgPool, table: &str) -> i64 {
    // `table` is one of this file's own literals.
    sqlx::query_scalar(sqlx::AssertSqlSafe(format!("SELECT count(*) FROM {table}")))
        .fetch_one(pool)
        .await
        .unwrap()
}

/// How many rows of the log of **Tags** created name `member`.
async fn created_by(pool: &PgPool, member: &LoggedIn) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM tag_creations WHERE member_id = $1")
        .bind(member.member.id().as_uuid())
        .fetch_one(pool)
        .await
        .unwrap()
}

/// Logs `count` **Tags** created by `member` `ago` (Postgres syntax) before now, as earlier
/// forms would have.
async fn log_created(pool: &PgPool, member: &LoggedIn, count: i32, ago: &str) {
    sqlx::query(
        "INSERT INTO tag_creations (id, member_id, created_at)
         SELECT gen_random_uuid(), $1, now() - $2::interval FROM generate_series(1, $3)",
    )
    .bind(member.member.id().as_uuid())
    .bind(ago)
    .bind(count)
    .execute(pool)
    .await
    .unwrap();
}

/// Moves every **Problem** posted, and every record of a **Removed** one, two minutes into
/// the past, so the cap by the minute lets the next post in. Nothing sleeps.
async fn let_posts_age(pool: &PgPool) {
    for statement in [
        "UPDATE problems SET created_at = created_at - interval '2 minutes'",
        "UPDATE removed_posts SET posted_at = posted_at - interval '2 minutes'",
    ] {
        sqlx::query(statement).execute(pool).await.unwrap();
    }
}

/// The folded form of every **Tag** that has a row, in order.
async fn tag_rows(pool: &PgPool) -> Vec<String> {
    sqlx::query_scalar("SELECT folded FROM tags ORDER BY folded")
        .fetch_all(pool)
        .await
        .unwrap()
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_twentieth_new_tag_of_a_day_passes_and_the_twenty_first_is_refused_on_editing_and_posting(
    pool: PgPool,
) {
    let ana = logged_in_member(&pool, "Ana").await;
    let edit_page = "/problemas/1-falta-alumbrado-en-el-parque/editar";
    post_problem_as(&pool, &ana, &tagged(FILED, &new_tags("a", 6))).await;
    // Each edit takes the last one's Tags off, which deletes their rows, and creates its own.
    for prefix in ["b", "c"] {
        let edited = edit_problem_as(&pool, &ana, 1, &tagged(FILED, &new_tags(prefix, 6))).await;
        assert_eq!(edited.status, StatusCode::SEE_OTHER);
    }

    let twentieth = edit_problem_as(&pool, &ana, 1, &tagged(FILED, &new_tags("d", 2))).await;
    let edited = edit_problem_as(&pool, &ana, 1, &tagged(FILED, "d1%2C+d2%2C+e1")).await;
    let_posts_age(&pool).await;
    let posted = post_problem_as(&pool, &ana, &tagged(ANOTHER, "e1")).await;

    assert_sent_to(
        &twentieth,
        "/problemas/1-falta-alumbrado-en-el-parque?aviso=editado",
    );
    // Every one created moments ago: the oldest leaves the day in just under 24 hours.
    assert_sent_to(
        &edited,
        &format!("{edit_page}?error=limite-etiquetas&horas=24"),
    );
    assert_sent_to(&posted, "/publicar?error=limite-etiquetas&horas=24");
    assert_eq!(tag_rows(&pool).await, ["d1", "d2"]);
    assert_eq!(count(&pool, "problems").await, 1);
    assert_eq!(created_by(&pool, &ana).await, 20);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_form_that_would_cross_the_cap_creates_no_tag_and_stores_nothing(pool: PgPool) {
    let ana = logged_in_member(&pool, "Ana").await;
    log_created(&pool, &ana, 18, "1 hour").await;

    let posted = post_problem_as(&pool, &ana, &tagged(FILED, &new_tags("a", 3))).await;

    // The 18 were created an hour ago: they leave the day in 23 hours.
    assert_sent_to(&posted, "/publicar?error=limite-etiquetas&horas=23");
    assert_eq!(count(&pool, "problems").await, 0);
    assert_eq!(count(&pool, "tags").await, 0);
    assert_eq!(count(&pool, "problem_tags").await, 0);
    assert_eq!(count(&pool, "problem_categories").await, 0);
    assert_eq!(created_by(&pool, &ana).await, 18);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_member_at_the_cap_still_posts_and_edits_with_tags_that_exist(pool: PgPool) {
    let ana = logged_in_member(&pool, "Ana").await;
    let beto = logged_in_member(&pool, "Beto").await;
    post_problem_as(&pool, &beto, &tagged(ANOTHER, "buses%2C+ciclov%C3%ADa")).await;
    log_created(&pool, &ana, 20, "1 hour").await;

    let posted = post_problem_as(&pool, &ana, &tagged(FILED, "Buses")).await;
    let edited = edit_problem_as(&pool, &ana, 2, &tagged(FILED, "CICLOVIA%2C+buses")).await;

    assert_eq!(posted.status, StatusCode::SEE_OTHER);
    assert_eq!(
        posted.header(header::LOCATION),
        "/problemas/2-falta-alumbrado-en-el-parque?aviso=publicado"
    );
    assert_sent_to(
        &edited,
        "/problemas/2-falta-alumbrado-en-el-parque?aviso=editado",
    );
    assert_eq!(created_by(&pool, &ana).await, 20);
    assert_eq!(count(&pool, "tags").await, 2);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_tag_whose_problem_was_removed_still_counts_toward_the_day(pool: PgPool) {
    let ana = logged_in_member(&pool, "Ana").await;
    log_created(&pool, &ana, 19, "1 hour").await;
    post_problem_as(&pool, &ana, &tagged(FILED, "nuevo")).await;
    let request = from_the_site(Method::POST, "/api/v1/problems/1/remove")
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .header(header::COOKIE, &ana.cookie)
        .body(Body::empty())
        .unwrap();
    let removed = Site::new(&pool).send_from(NODE_PEER, request).await;
    assert_eq!(removed.status, StatusCode::SEE_OTHER);
    assert_eq!(count(&pool, "tags").await, 0);
    let_posts_age(&pool).await;

    let posted = post_problem_as(&pool, &ana, &tagged(ANOTHER, "otro")).await;

    assert_sent_to(&posted, "/publicar?error=limite-etiquetas&horas=23");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_log_holds_who_created_each_new_tag_and_when_and_never_the_tag(pool: PgPool) {
    let ana = logged_in_member(&pool, "Ana").await;
    let beto = logged_in_member(&pool, "Beto").await;
    post_problem_as(&pool, &beto, &tagged(ANOTHER, "buses")).await;

    let posted = post_problem_as(&pool, &ana, &tagged(FILED, "Buses%2C+Pe%C3%B1%C3%B3n")).await;

    assert_sent_to(&posted, FIRST_PAGE.replace("/1-", "/2-").as_str());
    let columns: Vec<String> = sqlx::query_scalar(
        "SELECT column_name::text FROM information_schema.columns
         WHERE table_name = 'tag_creations' ORDER BY ordinal_position",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(columns, ["id", "member_id", "created_at"]);
    let anas: Vec<(Uuid, OffsetDateTime)> = sqlx::query_as(
        "SELECT member_id, created_at FROM tag_creations
         WHERE member_id = $1",
    )
    .bind(ana.member.id().as_uuid())
    .fetch_all(&pool)
    .await
    .unwrap();
    let posted_at: OffsetDateTime =
        sqlx::query_scalar("SELECT created_at FROM problems WHERE number = 2")
            .fetch_one(&pool)
            .await
            .unwrap();
    // Only "peñón" was new: "Buses" reused Beto's.
    assert_eq!(anas, [(ana.member.id().as_uuid(), posted_at)]);
}

// The hourly cleanup's two steps.

async fn clean_up(pool: &PgPool) {
    api::clean_up(pool, &common::empty_store(), &common::block_list_key())
        .await
        .unwrap();
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_cleanup_forgets_the_tags_created_more_than_a_day_ago_and_keeps_the_rest(pool: PgPool) {
    let ana = logged_in_member(&pool, "Ana").await;
    log_created(&pool, &ana, 2, "1 day 1 minute").await;
    log_created(&pool, &ana, 3, "23 hours 59 minutes").await;

    clean_up(&pool).await;

    assert_eq!(created_by(&pool, &ana).await, 3);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_cleanup_deletes_every_tag_no_problem_carries_and_keeps_one_a_hidden_problem_carries(
    pool: PgPool,
) {
    let ana = logged_in_member(&pool, "Ana").await;
    post_problem_as(&pool, &ana, &tagged(FILED, "oculta")).await;
    hide_the_first(&pool).await;
    let_posts_age(&pool).await;
    post_problem_as(&pool, &ana, &tagged(ANOTHER, "visible")).await;
    // As a release rolled back to leaves one: its removal deletes the links by `ON DELETE`,
    // and not the row.
    sqlx::query("INSERT INTO tags (id, folded, display) VALUES ($1, 'huerfana', 'huérfana')")
        .bind(Uuid::now_v7())
        .execute(&pool)
        .await
        .unwrap();

    clean_up(&pool).await;

    assert_eq!(tag_rows(&pool).await, ["oculta", "visible"]);
    assert_eq!(count(&pool, "problem_tags").await, 2);
}
