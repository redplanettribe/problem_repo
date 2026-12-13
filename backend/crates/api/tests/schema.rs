//! The schema check `backend serve` runs at startup (ADR 0007): every migration embedded in the
//! binary must be applied, while migrations the binary does not know (applied by a newer
//! release before a rollback) are tolerated. Also what the migrations leave behind that no
//! query reads yet, and what a search finds among the rows an older release writes.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use api::{MIGRATOR, SchemaError, check_schema};
use axum::http::{Method, StatusCode};
use sqlx::PgPool;

use common::send;

fn embedded_versions() -> Vec<i64> {
    MIGRATOR
        .iter()
        .filter(|migration| !migration.migration_type.is_down_migration())
        .map(|migration| migration.version)
        .collect()
}

fn missing(result: Result<(), SchemaError>) -> Vec<i64> {
    match result {
        Err(SchemaError::Missing(versions)) => versions,
        other => panic!("expected missing migrations, got {other:?}"),
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_fully_migrated_database_passes(pool: PgPool) {
    check_schema(&pool).await.unwrap();
}

#[sqlx::test(migrations = false)]
async fn a_database_never_migrated_fails_with_every_embedded_migration(pool: PgPool) {
    assert_eq!(missing(check_schema(&pool).await), embedded_versions());
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_missing_migration_fails_naming_it(pool: PgPool) {
    let latest = *embedded_versions().last().unwrap();
    sqlx::query("DELETE FROM _sqlx_migrations WHERE version = $1")
        .bind(latest)
        .execute(&pool)
        .await
        .unwrap();

    assert_eq!(missing(check_schema(&pool).await), vec![latest]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_migration_that_failed_counts_as_not_applied(pool: PgPool) {
    let latest = *embedded_versions().last().unwrap();
    sqlx::query("UPDATE _sqlx_migrations SET success = false WHERE version = $1")
        .bind(latest)
        .execute(&pool)
        .await
        .unwrap();

    assert_eq!(missing(check_schema(&pool).await), vec![latest]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_newer_unknown_migration_is_tolerated(pool: PgPool) {
    // What a rollback sees: a newer release applied a migration this binary does not embed.
    sqlx::query(
        "INSERT INTO _sqlx_migrations (version, description, success, checksum, execution_time)
         VALUES (99991231235959, 'from a newer release', true, '\\x00', 0)",
    )
    .execute(&pool)
    .await
    .unwrap();

    check_schema(&pool).await.unwrap();
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_fully_migrated_database_has_the_search_extensions(pool: PgPool) {
    // Keyword search needs them (ADR 0023).
    let installed: Vec<String> = sqlx::query_scalar(
        "SELECT extname::text FROM pg_extension
         WHERE extname IN ('unaccent', 'pg_trgm') ORDER BY extname",
    )
    .fetch_all(&pool)
    .await
    .unwrap();

    assert_eq!(installed, ["pg_trgm", "unaccent"]);
}

/// The migration that gives every Problem its number (ADR 0018).
const NUMBER_PROBLEMS: i64 = 20261211130000;

#[sqlx::test(migrations = false)]
async fn problems_that_predate_their_numbers_are_numbered_in_order_of_creation(pool: PgPool) {
    let before = embedded_versions()
        .into_iter()
        .take_while(|version| *version < NUMBER_PROBLEMS)
        .last()
        .unwrap();
    MIGRATOR.run_to(before, &pool).await.unwrap();
    // Inserted out of order of creation, two of them at the same instant so the id breaks the tie.
    sqlx::query(
        "INSERT INTO problems (id, title, description, created_at)
         VALUES ('019af5a0-6c00-7000-8000-000000000003', 'Third', '', '2026-03-01Z'),
                ('019af5a0-6c00-7000-8000-000000000002', 'Second', '', '2026-02-01Z'),
                ('019af5a0-6c00-7000-8000-000000000001', 'First', '', '2026-02-01Z')",
    )
    .execute(&pool)
    .await
    .unwrap();

    MIGRATOR.run(&pool).await.unwrap();
    sqlx::query("INSERT INTO problems (title, description) VALUES ('Fourth', '')")
        .execute(&pool)
        .await
        .unwrap();

    let numbered: Vec<(i64, String)> =
        sqlx::query_as("SELECT number, title FROM problems ORDER BY number")
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(
        numbered,
        [
            (1, "First".to_owned()),
            (2, "Second".to_owned()),
            (3, "Third".to_owned()),
            (4, "Fourth".to_owned()),
        ]
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_second_vote_by_the_same_member_on_the_same_problem_is_refused(pool: PgPool) {
    // One Vote per Member per Problem is a rule the schema itself holds (spec #237).
    sqlx::query(
        "INSERT INTO members (id, username, username_folded, consented_at, consent_version)
         VALUES ('019af5a0-6c00-7000-8000-0000000000a1', 'vecina', 'vecina', now(), 2)",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO problems (id, title, description)
         VALUES ('019af5a0-6c00-7000-8000-000000000001', 'Sin agua', '')",
    )
    .execute(&pool)
    .await
    .unwrap();
    let cast = "INSERT INTO votes (problem_id, member_id, cast_at)
                VALUES ('019af5a0-6c00-7000-8000-000000000001',
                        '019af5a0-6c00-7000-8000-0000000000a1', now())";
    sqlx::query(cast).execute(&pool).await.unwrap();

    let second = sqlx::query(cast).execute(&pool).await.unwrap_err();

    let refusal = second.as_database_error().unwrap();
    assert_eq!(refusal.constraint(), Some("votes_pkey"));
}

/// The Member the tests below post, vote and remove as.
const MEMBER: &str = "019af5a0-6c00-7000-8000-0000000000a1";
/// The Problem the tests below vote on, report and delete.
const PROBLEM: &str = "019af5a0-6c00-7000-8000-000000000001";

async fn insert_member(pool: &PgPool) {
    sqlx::query(
        "INSERT INTO members (id, username, username_folded, consented_at, consent_version)
         VALUES ($1::uuid, 'vecina', 'vecina', now(), 2)",
    )
    .bind(MEMBER)
    .execute(pool)
    .await
    .unwrap();
}

/// Records a Removed post of `kind` and `number`, posted by the Member above.
async fn record_removal(pool: &PgPool, kind: &str, number: i64) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO removed_posts (kind, number, posted_at, removed_at, posted_by)
         VALUES ($1, $2, now() - interval '1 hour', now(), $3::uuid)",
    )
    .bind(kind)
    .bind(number)
    .bind(MEMBER)
    .execute(pool)
    .await
    .map(|_| ())
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_second_record_of_the_same_removed_post_is_refused(pool: PgPool) {
    // A kind and number name at most one Removed post (spec #249, ADR 0018).
    insert_member(&pool).await;
    record_removal(&pool, "problem", 7).await.unwrap();

    let second = record_removal(&pool, "problem", 7).await.unwrap_err();

    let refusal = second.as_database_error().unwrap();
    assert_eq!(refusal.constraint(), Some("removed_posts_pkey"));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_removed_problem_and_a_removed_solution_may_share_a_number(pool: PgPool) {
    insert_member(&pool).await;
    record_removal(&pool, "problem", 7).await.unwrap();

    record_removal(&pool, "solution", 7).await.unwrap();
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_record_of_an_unknown_kind_is_refused(pool: PgPool) {
    insert_member(&pool).await;

    let refusal = record_removal(&pool, "comment", 7).await.unwrap_err();

    assert_eq!(
        refusal.as_database_error().unwrap().constraint(),
        Some("removed_posts_kind_is_known")
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn deleting_a_member_row_clears_them_from_their_records_and_keeps_the_records(pool: PgPool) {
    // After a rollback, a release older than removing deletes a leaving Member's row (ADR 0007).
    insert_member(&pool).await;
    record_removal(&pool, "problem", 7).await.unwrap();

    sqlx::query("DELETE FROM members WHERE id = $1::uuid")
        .bind(MEMBER)
        .execute(&pool)
        .await
        .unwrap();

    let posters: Vec<Option<uuid::Uuid>> =
        sqlx::query_scalar("SELECT posted_by FROM removed_posts WHERE number = 7")
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(posters, [None]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn deleting_a_problem_row_deletes_its_reports_and_votes(pool: PgPool) {
    // Removing a Problem erases what is attached to it (ADR 0022, spec #249).
    insert_member(&pool).await;
    sqlx::query("INSERT INTO problems (id, title, description) VALUES ($1::uuid, 'Sin agua', '')")
        .bind(PROBLEM)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO votes (problem_id, member_id, cast_at) VALUES ($1::uuid, $2::uuid, now())",
    )
    .bind(PROBLEM)
    .bind(MEMBER)
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO reports (problem_id, reason, text, received_at)
         VALUES ($1::uuid, 'spam', 'Publicidad', now())",
    )
    .bind(PROBLEM)
    .execute(&pool)
    .await
    .unwrap();

    sqlx::query("DELETE FROM problems")
        .execute(&pool)
        .await
        .unwrap();

    let left: (i64, i64) =
        sqlx::query_as("SELECT (SELECT count(*) FROM votes), (SELECT count(*) FROM reports)")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(left, (0, 0));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_problem_has_no_edit_date_until_it_is_edited(pool: PgPool) {
    // A Problem the release before editing posts, naming its columns, is not edited (spec #249).
    sqlx::query("INSERT INTO problems (title, description) VALUES ('Sin agua', '')")
        .execute(&pool)
        .await
        .unwrap();

    let edited: Option<time::OffsetDateTime> = sqlx::query_scalar("SELECT edited_at FROM problems")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(edited, None);
}

/// One text of every kind the two folds of ADR 0013 must agree on (spec #268, "Folding"): every
/// letter the fold handles, in both cases, other accented letters, digits and punctuation.
///
/// Capitals outside Spanish, such as `Ç` and `Ö`, are left out on purpose: the database
/// lowercases every capital Unicode knows and the `domain` crate only ASCII and the Spanish
/// letters, so they differ there, and search is the more forgiving one (spec #268, "One
/// difference is accepted").
const FOLD_SAMPLE: [&str; 9] = [
    "áéíóúüñ",
    "ÁÉÍÓÚÜÑ",
    "Organización del JARDÍN de los niños",
    "Pingüino en el AÑO",
    "abcxyz ABCXYZ",
    "àèìòù âêîôû ç ö ã ø ß",
    "0123456789",
    "¿Qué? ¡Sí! «comillas» - (paréntesis), punto. 50% @#&*/_",
    "",
];

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_database_and_the_domain_crate_fold_every_sample_alike(pool: PgPool) {
    for text in FOLD_SAMPLE {
        let in_the_database: String = sqlx::query_scalar("SELECT search_fold($1)")
            .bind(text)
            .fetch_one(&pool)
            .await
            .unwrap();

        assert_eq!(
            in_the_database,
            domain::text::fold_all(text),
            "folding {text:?}"
        );
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_fold_is_immutable_so_a_generated_column_may_use_it(pool: PgPool) {
    let volatility: String =
        sqlx::query_scalar("SELECT provolatile::text FROM pg_proc WHERE proname = 'search_fold'")
            .fetch_one(&pool)
            .await
            .unwrap();

    assert_eq!(volatility, "i");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_problems_search_column_is_generated_and_indexed_with_gin(pool: PgPool) {
    let generated: String = sqlx::query_scalar(
        "SELECT attgenerated::text FROM pg_attribute
         WHERE attrelid = 'problems'::regclass AND attname = 'search'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    let index_methods: Vec<String> = sqlx::query_scalar(
        "SELECT am.amname::text FROM pg_index i
         JOIN pg_class c ON c.oid = i.indexrelid
         JOIN pg_am am ON am.oid = c.relam
         JOIN pg_attribute a ON a.attrelid = i.indrelid AND a.attnum = ANY (i.indkey)
         WHERE i.indrelid = 'problems'::regclass AND a.attname = 'search'",
    )
    .fetch_all(&pool)
    .await
    .unwrap();

    assert_eq!(generated, "s", "stored generated");
    assert_eq!(index_methods, ["gin"]);
}

/// The words of the Problem's search text, without their positions and weights.
async fn search_words(pool: &PgPool) -> Vec<String> {
    sqlx::query_scalar("SELECT unnest(tsvector_to_array(search)) FROM problems ORDER BY 1")
        .fetch_all(pool)
        .await
        .unwrap()
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_problem_posted_without_naming_its_search_text_has_it_filled_in(pool: PgPool) {
    // What the release before search runs: it names its columns and never `search` (ADR 0007).
    sqlx::query(
        "INSERT INTO problems (title, description, place)
         VALUES ('Organización del JARDÍN', 'Faltan árboles', 'Barrio Niño')",
    )
    .execute(&pool)
    .await
    .unwrap();

    let words = search_words(&pool).await;

    for expected in [
        "organiz",
        "organizacion",
        "jardin",
        "falt",
        "arbol",
        "barri",
        "niñ",
        "nin",
    ] {
        assert!(
            words.contains(&expected.to_owned()),
            "{expected:?} in {words:?}"
        );
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_problem_posted_by_the_release_before_search_is_found_by_a_word_typed_without_its_accent(
    pool: PgPool,
) {
    // The release before search posts with this statement, which never names `search`; it still
    // serves while the migration runs, and again after a rollback (ADR 0007). What it posts
    // must be found by the search of the release that added the column.
    sqlx::query(
        "INSERT INTO problems (id, title, description, place, posted_by, created_at, updated_at)
         VALUES (gen_random_uuid(), 'Los baños del JARDÍN', 'Faltan árboles', 'Barrio Niño',
                 NULL, now(), now())",
    )
    .execute(&pool)
    .await
    .unwrap();

    // Only the fold finds `banos`: the stemmer drops the í of `jardín` but keeps the ñ of `baños`.
    let response = send(
        &pool,
        Method::GET,
        "/api/v1/problems/search?q=banos+jardin",
        None,
    )
    .await;

    assert_eq!(response.status, StatusCode::OK, "{}", response.body);
    assert_eq!(response.body["similar"], false);
    assert_eq!(response.body["total"], 1);
    assert_eq!(response.body["items"][0]["title"], "Los baños del JARDÍN");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_search_text_weighs_the_title_above_the_place_above_the_description(pool: PgPool) {
    sqlx::query(
        "INSERT INTO problems (title, description, place) VALUES ('semáforo', 'basura', 'parque')",
    )
    .execute(&pool)
    .await
    .unwrap();

    let weighted: Vec<String> = sqlx::query_scalar(
        "SELECT lexeme || ':' || array_to_string(weights, ',')
         FROM problems, unnest(search) ORDER BY lexeme",
    )
    .fetch_all(&pool)
    .await
    .unwrap();

    // Each word twice, as written and folded, which stem alike here.
    assert_eq!(weighted, ["basur:C,C", "parqu:B,B", "semafor:A,A"]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_problem_whose_title_is_edited_has_the_new_titles_words_and_none_of_the_old(
    pool: PgPool,
) {
    sqlx::query("INSERT INTO problems (title, description) VALUES ('Sin agua', '')")
        .execute(&pool)
        .await
        .unwrap();

    sqlx::query("UPDATE problems SET title = 'Semáforo roto'")
        .execute(&pool)
        .await
        .unwrap();

    assert_eq!(search_words(&pool).await, ["rot", "semafor"]);
}
