//! What a maintainer's `backend tag refuse`, `backend tag allow` and `backend tag merge` do
//! (spec #311, "Refusing, allowing and merging"), through the functions the `backend` binary
//! calls, and how the posting and edit forms honour them through the router, on a freshly
//! migrated Postgres per test. What search finds after each is in `search.rs`.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use api::{
    TagCommandError, TagToMerge, allow_tag_by_name, merge_tag_by_name, refuse_tag_by_name,
    tag_given,
};
use axum::http::{Method, StatusCode, header};
use serde_json::json;
use sqlx::PgPool;

use common::{
    LoggedIn, TestResponse, edit_problem_as, hide_the_first, logged_in_member, post_problem_as,
    send,
};

/// A Problem's text and Category, titled `title` (with `+` for spaces), to which a post adds
/// its Tags.
fn filed(title: &str) -> String {
    format!("title={title}&description=Desde+marzo+no+hay+luz.&category=seguridad")
}

/// Asserts the form was saved: sent on with no `error=`.
fn assert_saved(response: &TestResponse) {
    assert_eq!(response.status, StatusCode::SEE_OTHER, "{}", response.body);
    let location = response.header(header::LOCATION);
    assert!(!location.contains("error="), "{location}");
}

fn assert_sent_to(response: &TestResponse, location: &str) {
    assert_eq!(response.status, StatusCode::SEE_OTHER, "{}", response.body);
    assert_eq!(response.header(header::LOCATION), location);
}

/// A new **Member** named `username` posts a Problem titled `title` carrying `tags`, as typed
/// and form-encoded; each post here is its own Member's, so no posting cap is reached.
async fn posted(pool: &PgPool, username: &str, title: &str, tags: &str) -> LoggedIn {
    let member = logged_in_member(pool, username).await;
    let response = post_problem_as(pool, &member, &format!("{}&tags={tags}", filed(title))).await;
    assert_saved(&response);
    member
}

/// The **Tags** the **Problem** numbered `number` is read with.
async fn tags_of(pool: &PgPool, number: i64) -> serde_json::Value {
    let read = send(
        pool,
        Method::GET,
        &format!("/api/v1/problems/{number}"),
        None,
    )
    .await;
    read.body["tags"].clone()
}

/// The **Tags** each Problem carries, Hidden ones included, as its number and the display
/// forms by folded form, by number.
async fn carried(pool: &PgPool) -> Vec<(i64, Vec<String>)> {
    sqlx::query_as(
        "SELECT number,
                ARRAY(SELECT display FROM problem_tags JOIN tags ON tags.id = tag_id
                      WHERE problem_id = problems.id ORDER BY folded)
         FROM problems ORDER BY number",
    )
    .fetch_all(pool)
    .await
    .unwrap()
}

/// Every **Tag's** row, as its folded and display forms, by folded form.
async fn stored_tags(pool: &PgPool) -> Vec<(String, String)> {
    sqlx::query_as("SELECT folded, display FROM tags ORDER BY folded")
        .fetch_all(pool)
        .await
        .unwrap()
}

/// Every merge remembered, as the folded form typed and the display form it stands for.
async fn merges(pool: &PgPool) -> Vec<(String, String)> {
    sqlx::query_as("SELECT folded, display FROM merged_tags ORDER BY folded")
        .fetch_all(pool)
        .await
        .unwrap()
}

async fn count(pool: &PgPool, table: &str) -> i64 {
    // `table` is one of this file's own literals.
    sqlx::query_scalar(sqlx::AssertSqlSafe(format!("SELECT count(*) FROM {table}")))
        .fetch_one(pool)
        .await
        .unwrap()
}

/// How many **Problems** carry an edit mark.
async fn edited(pool: &PgPool) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM problems WHERE edited_at IS NOT NULL")
        .fetch_one(pool)
        .await
        .unwrap()
}

async fn refuse(pool: &PgPool, tag: &str) -> u64 {
    refuse_tag_by_name(pool, &tag_given(tag).unwrap())
        .await
        .unwrap()
}

async fn merge(pool: &PgPool, from: &str, into: &str) -> Result<u64, TagCommandError> {
    merge_tag_by_name(pool, &TagToMerge::read(from, into).unwrap()).await
}

fn strings(displays: &[&str]) -> Vec<String> {
    displays
        .iter()
        .map(|display| (*display).to_owned())
        .collect()
}

// Refusing.

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_refused_tag_comes_off_every_problem_hidden_ones_too_and_leaves_no_row(pool: PgPool) {
    posted(&pool, "Ana", "Uno", "groser%C3%ADa%2C+metro").await;
    posted(&pool, "Beto", "Dos", "Groseria").await;
    posted(&pool, "Carla", "Tres", "metro").await;
    hide_the_first(&pool).await;

    let touched = refuse(&pool, "GROSERÍA").await;

    assert_eq!(touched, 2);
    assert_eq!(
        carried(&pool).await,
        [
            (1, strings(&["metro"])),
            (2, strings(&[])),
            (3, strings(&["metro"])),
        ]
    );
    assert_eq!(
        stored_tags(&pool).await,
        [("metro".to_owned(), "metro".to_owned())]
    );
    assert_eq!(tags_of(&pool, 2).await, json!([]));
    assert_eq!(edited(&pool).await, 0);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_word_no_problem_carries_is_refused_too(pool: PgPool) {
    let touched = refuse(&pool, "groseria").await;

    assert_eq!(touched, 0);
    let refused: Vec<String> = sqlx::query_scalar("SELECT folded FROM refused_tags")
        .fetch_all(&pool)
        .await
        .unwrap();
    assert_eq!(refused, ["groseria"]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_post_holding_a_refused_tag_in_any_spelling_is_refused_naming_it_and_stores_nothing(
    pool: PgPool,
) {
    let ana = logged_in_member(&pool, "Ana").await;
    refuse(&pool, "groseria").await;

    let response = post_problem_as(
        &pool,
        &ana,
        &format!("{}&tags=metro%2C+GROSER%C3%8DA", filed("Uno")),
    )
    .await;

    assert_sent_to(
        &response,
        "/publicar?error=etiqueta-no-disponible&etiqueta=groser%C3%ADa",
    );
    assert_eq!(count(&pool, "problems").await, 0);
    assert_eq!(count(&pool, "tags").await, 0);
    assert_eq!(count(&pool, "tag_creations").await, 0);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn an_edit_holding_a_refused_tag_is_refused_naming_it_and_writes_nothing(pool: PgPool) {
    let ana = posted(&pool, "Ana", "Uno", "metro").await;
    refuse(&pool, "groseria").await;

    let response = edit_problem_as(
        &pool,
        &ana,
        1,
        &format!("{}&tags=metro%2C+Groseria", filed("Otro+titulo")),
    )
    .await;

    assert_sent_to(
        &response,
        "/problemas/1-uno/editar?error=etiqueta-no-disponible&etiqueta=groseria",
    );
    assert_eq!(carried(&pool).await, [(1, strings(&["metro"]))]);
    assert_eq!(edited(&pool).await, 0);
}

// Allowing.

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn an_allowed_tag_may_be_typed_again_and_is_put_back_on_no_problem(pool: PgPool) {
    posted(&pool, "Ana", "Uno", "pelado%2C+metro").await;
    refuse(&pool, "pelado").await;

    allow_tag_by_name(&pool, &tag_given("Pelado").unwrap())
        .await
        .unwrap();

    assert_eq!(carried(&pool).await, [(1, strings(&["metro"]))]);
    assert_eq!(count(&pool, "refused_tags").await, 0);
    posted(&pool, "Beto", "Dos", "pelado").await;
    assert_eq!(tags_of(&pool, 2).await, json!(["pelado"]));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn allowing_a_tag_that_is_not_refused_changes_nothing(pool: PgPool) {
    let allowed = allow_tag_by_name(&pool, &tag_given("pelado").unwrap()).await;

    assert_eq!(
        allowed,
        Err(TagCommandError::NotRefused("pelado".to_owned()))
    );
}

// Merging.

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_merge_moves_every_problem_to_the_target_once_and_deletes_the_first_tags_row(
    pool: PgPool,
) {
    posted(&pool, "Ana", "Uno", "basuras%2C+metro").await;
    posted(&pool, "Beto", "Dos", "basura%2C+basuras").await;
    posted(&pool, "Carla", "Tres", "metro").await;
    hide_the_first(&pool).await;

    let touched = merge(&pool, "Basuras", "basura").await;

    assert_eq!(touched, Ok(2));
    assert_eq!(
        carried(&pool).await,
        [
            (1, strings(&["basura", "metro"])),
            (2, strings(&["basura"])),
            (3, strings(&["metro"])),
        ]
    );
    assert_eq!(
        stored_tags(&pool).await,
        [
            ("basura".to_owned(), "basura".to_owned()),
            ("metro".to_owned(), "metro".to_owned()),
        ]
    );
    assert_eq!(edited(&pool).await, 0);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn after_a_merge_the_old_word_on_a_form_is_stored_as_the_target_and_creates_nothing(
    pool: PgPool,
) {
    posted(&pool, "Ana", "Uno", "basura").await;
    merge(&pool, "basuras", "basura").await.unwrap();
    let beto = logged_in_member(&pool, "Beto").await;
    // Beto is at the cap on new Tags: the merged word costs nothing.
    sqlx::query(
        "INSERT INTO tag_creations (member_id, created_at)
         SELECT $1, now() - interval '1 hour' FROM generate_series(1, 20)",
    )
    .bind(beto.member.id().as_uuid())
    .execute(&pool)
    .await
    .unwrap();

    let response = post_problem_as(
        &pool,
        &beto,
        &format!("{}&tags=Basuras%2C+basura", filed("Dos")),
    )
    .await;

    assert_saved(&response);
    assert_eq!(tags_of(&pool, 2).await, json!(["basura"]));
    assert_eq!(
        stored_tags(&pool).await,
        [("basura".to_owned(), "basura".to_owned())]
    );
    assert_eq!(count(&pool, "tag_creations").await, 21);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn after_a_merge_the_old_word_on_the_edit_form_is_stored_as_the_target(pool: PgPool) {
    let ana = posted(&pool, "Ana", "Uno", "metro").await;
    merge(&pool, "basuras", "basura").await.unwrap();

    let response = edit_problem_as(
        &pool,
        &ana,
        1,
        &format!("{}&tags=metro%2C+basuras", filed("Uno")),
    )
    .await;

    assert_saved(&response);
    assert_eq!(tags_of(&pool, 1).await, json!(["basura", "metro"]));
}

/// Logs `count` **Tags** created by `member` an hour ago, as earlier forms would have.
async fn log_created(pool: &PgPool, member: &LoggedIn, count: i32) {
    sqlx::query(
        "INSERT INTO tag_creations (id, member_id, created_at)
         SELECT gen_random_uuid(), $1, now() - interval '1 hour' FROM generate_series(1, $2)",
    )
    .bind(member.member.id().as_uuid())
    .bind(count)
    .execute(pool)
    .await
    .unwrap();
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_word_merged_into_a_tag_with_no_row_is_free_of_the_cap_on_a_post(pool: PgPool) {
    // No Problem carries either word, so the merge leaves `basura` with no row.
    merge(&pool, "basuras", "basura").await.unwrap();
    let beto = logged_in_member(&pool, "Beto").await;
    log_created(&pool, &beto, 20).await;

    let typed_new = post_problem_as(&pool, &beto, &format!("{}&tags=otra", filed("Uno"))).await;
    let merged = post_problem_as(&pool, &beto, &format!("{}&tags=Basuras", filed("Uno"))).await;

    assert_sent_to(&typed_new, "/publicar?error=limite-etiquetas&horas=23");
    assert_saved(&merged);
    assert_eq!(tags_of(&pool, 1).await, json!(["basura"]));
    assert_eq!(
        stored_tags(&pool).await,
        [("basura".to_owned(), "basura".to_owned())]
    );
    assert_eq!(count(&pool, "tag_creations").await, 20);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_word_merged_into_a_tag_whose_last_problem_dropped_it_is_free_of_the_cap_on_an_edit(
    pool: PgPool,
) {
    let ana = posted(&pool, "Ana", "Uno", "basura").await;
    merge(&pool, "basuras", "basura").await.unwrap();
    // The edit takes `basura` off its last Problem, which deletes its row.
    let dropped = edit_problem_as(&pool, &ana, 1, &filed("Uno")).await;
    assert_saved(&dropped);
    assert!(stored_tags(&pool).await.is_empty());
    log_created(&pool, &ana, 19).await;

    let typed_new = edit_problem_as(&pool, &ana, 1, &format!("{}&tags=otra", filed("Uno"))).await;
    let merged = edit_problem_as(&pool, &ana, 1, &format!("{}&tags=basuras", filed("Uno"))).await;

    assert_sent_to(
        &typed_new,
        "/problemas/1-uno/editar?error=limite-etiquetas&horas=23",
    );
    assert_saved(&merged);
    assert_eq!(tags_of(&pool, 1).await, json!(["basura"]));
    assert_eq!(
        stored_tags(&pool).await,
        [("basura".to_owned(), "basura".to_owned())]
    );
    assert_eq!(count(&pool, "tag_creations").await, 20);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn six_tags_after_merging_pass_and_seven_do_not(pool: PgPool) {
    merge(&pool, "basuras", "uno").await.unwrap();
    let ana = logged_in_member(&pool, "Ana").await;
    let beto = logged_in_member(&pool, "Beto").await;

    let seven = post_problem_as(
        &pool,
        &ana,
        &format!(
            "{}&tags=uno%2Cdos%2Ctres%2Ccuatro%2Ccinco%2Cseis%2Csiete",
            filed("Uno")
        ),
    )
    .await;
    let six = post_problem_as(
        &pool,
        &beto,
        &format!(
            "{}&tags=uno%2Cdos%2Ctres%2Ccuatro%2Ccinco%2Cseis%2Cbasuras",
            filed("Dos")
        ),
    )
    .await;

    assert_sent_to(&seven, "/publicar?error=etiquetas-demasiadas");
    assert_saved(&six);
    assert_eq!(count(&pool, "problem_tags").await, 6);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_merge_of_the_target_into_a_third_moves_the_first_along(pool: PgPool) {
    merge(&pool, "basuras", "basura").await.unwrap();
    posted(&pool, "Ana", "Uno", "basura").await;

    let touched = merge(&pool, "basura", "residuos").await;

    assert_eq!(touched, Ok(1));
    assert_eq!(
        merges(&pool).await,
        [
            ("basura".to_owned(), "residuos".to_owned()),
            ("basuras".to_owned(), "residuos".to_owned()),
        ]
    );
    posted(&pool, "Beto", "Dos", "Basuras").await;
    assert_eq!(
        carried(&pool).await,
        [(1, strings(&["residuos"])), (2, strings(&["residuos"]))]
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_merge_into_a_tag_that_does_not_exist_creates_it_with_the_display_form_given(
    pool: PgPool,
) {
    posted(&pool, "Ana", "Uno", "ciclovia").await;

    merge(&pool, "ciclovia", "Ciclovía Norte").await.unwrap();

    assert_eq!(tags_of(&pool, 1).await, json!(["ciclovía norte"]));
    assert_eq!(
        stored_tags(&pool).await,
        [("ciclovia norte".to_owned(), "ciclovía norte".to_owned())]
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_merge_into_a_spelling_that_folds_alike_fixes_the_display_form(pool: PgPool) {
    posted(&pool, "Ana", "Uno", "ciclovia").await;

    let touched = merge(&pool, "ciclovia", "ciclovía").await;

    assert_eq!(touched, Ok(1));
    assert_eq!(tags_of(&pool, 1).await, json!(["ciclovía"]));
    assert_eq!(
        stored_tags(&pool).await,
        [("ciclovia".to_owned(), "ciclovía".to_owned())]
    );
    assert_eq!(merges(&pool).await, []);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_merge_into_a_refused_tag_is_refused_and_changes_nothing(pool: PgPool) {
    posted(&pool, "Ana", "Uno", "basuras").await;
    refuse(&pool, "basura").await;

    let merged = merge(&pool, "basuras", "Basura").await;

    assert_eq!(
        merged,
        Err(TagCommandError::TargetRefused("basura".to_owned()))
    );
    assert_eq!(carried(&pool).await, [(1, strings(&["basuras"]))]);
    assert_eq!(merges(&pool).await, []);
}

#[test]
fn a_misshapen_tag_is_not_read() {
    assert!(tag_given("#basura").is_err());
    assert!(TagToMerge::read("basuras", "x").is_err());
    assert!(TagToMerge::read("bas#uras", "basura").is_err());
}
