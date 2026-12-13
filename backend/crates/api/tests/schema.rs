//! The schema check `backend serve` runs at startup (ADR 0007): every migration embedded in the
//! binary must be applied, while migrations the binary does not know (applied by a newer
//! release before a rollback) are tolerated. Also what the migrations leave behind that no
//! query reads yet.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

use api::{MIGRATOR, SchemaError, check_schema};
use sqlx::PgPool;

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
