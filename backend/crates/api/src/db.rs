//! Database schema: the migrations embedded in the binary and the startup check against them.

use std::collections::HashSet;

use sqlx::migrate::Migrator;
use sqlx::{AssertSqlSafe, PgPool};

/// Every migration in `backend/migrations`, embedded at compile time. Forward-only and
/// timestamped; applied by `backend migrate` (ADR 0007) and by `#[sqlx::test]`.
pub static MIGRATOR: Migrator = sqlx::migrate!("../../migrations");

#[derive(Debug, thiserror::Error)]
pub enum SchemaError {
    /// Embedded migrations the database has not applied successfully, oldest first.
    #[error(
        "the database schema is behind this binary: migrations {0:?} are not applied; run `backend migrate`"
    )]
    Missing(Vec<i64>),
    #[error("cannot read the applied migrations")]
    Database(#[from] sqlx::Error),
}

/// Fails when a migration embedded in the binary is not applied, so `serve` never answers
/// against an older schema (ADR 0007). Applied migrations the binary does not know are
/// tolerated: after a rollback, the previous release runs against the newer, compatible schema
/// (expand/contract). Only reads; applying migrations is `backend migrate`'s job.
pub async fn check_schema(pool: &PgPool) -> Result<(), SchemaError> {
    let table = &MIGRATOR.table_name;
    let table_exists = sqlx::query_scalar!(
        r#"SELECT to_regclass($1) IS NOT NULL AS "exists!""#,
        table.as_ref()
    )
    .fetch_one(pool)
    .await?;
    let applied: HashSet<i64> = if table_exists {
        // The table name is sqlx's constant, not input.
        sqlx::query_scalar(AssertSqlSafe(format!(
            "SELECT version FROM {table} WHERE success"
        )))
        .fetch_all(pool)
        .await?
        .into_iter()
        .collect()
    } else {
        HashSet::new()
    };

    let missing: Vec<i64> = MIGRATOR
        .iter()
        .filter(|migration| !migration.migration_type.is_down_migration())
        .map(|migration| migration.version)
        .filter(|version| !applied.contains(version))
        .collect();
    if missing.is_empty() {
        Ok(())
    } else {
        Err(SchemaError::Missing(missing))
    }
}
