//! The restore of a database backup, as every test that needs one simulates it.
//!
//! Restored means one thing here: every table and every sequence holds what it held when the
//! backup was taken, and nothing since. The schema stays as it is, since the migrations run
//! first on a restored database too.

use sqlx::{PgConnection, PgPool};

/// What the database held at one moment.
pub struct Backup {
    /// Each table with its rows, as [`rows_of`] reads them.
    tables: Vec<(String, String)>,
    /// Each sequence with its last value and whether that one was handed out.
    sequences: Vec<(String, i64, bool)>,
}

impl Backup {
    /// The rows it holds of each of `tables`, as [`rows_in`] reads them from the database.
    pub fn rows_in(&self, tables: &[&str]) -> Vec<String> {
        tables.iter().map(|table| self.rows_of(table)).collect()
    }

    fn rows_of(&self, table: &str) -> String {
        let found = self.tables.iter().find(|(name, _)| name == table);
        found
            .unwrap_or_else(|| panic!("no table {table}"))
            .1
            .clone()
    }

    /// Where the sequence `name` stood: its last value, and whether that one was handed out.
    pub fn sequence(&self, name: &str) -> (i64, bool) {
        let found = self.sequences.iter().find(|(held, _, _)| held == name);
        let (_, last_value, is_called) = found.unwrap_or_else(|| panic!("no sequence {name}"));
        (*last_value, *is_called)
    }
}

/// Takes a backup of the whole database.
pub async fn back_up(pool: &PgPool) -> Backup {
    // Not the record of the migrations: it is the schema's, which a restore leaves.
    let names: Vec<String> = sqlx::query_scalar(
        "SELECT tablename::text FROM pg_tables
         WHERE schemaname = current_schema() AND tablename <> '_sqlx_migrations'
         ORDER BY tablename",
    )
    .fetch_all(pool)
    .await
    .unwrap();
    let mut tables = Vec::new();
    for name in names {
        let rows = rows_of(pool, &name, "to_jsonb(t)").await;
        tables.push((name, rows));
    }
    let names: Vec<String> = sqlx::query_scalar(
        "SELECT sequencename::text FROM pg_sequences WHERE schemaname = current_schema()",
    )
    .fetch_all(pool)
    .await
    .unwrap();
    let mut sequences = Vec::new();
    for name in names {
        let sql = format!("SELECT last_value, is_called FROM {name}");
        let (last_value, is_called) = sqlx::query_as(sqlx::AssertSqlSafe(sql))
            .fetch_one(pool)
            .await
            .unwrap();
        sequences.push((name, last_value, is_called));
    }
    Backup { tables, sequences }
}

/// Restores `backup`: what the database holds is replaced by what it held then.
pub async fn restore(pool: &PgPool, backup: &Backup) {
    let mut transaction = pool.begin().await.unwrap();
    // No reference is checked and no trigger runs, so the tables need no order, as `pg_restore`
    // adds both only once the rows are in.
    sqlx::query("SET LOCAL session_replication_role = replica")
        .execute(&mut *transaction)
        .await
        .unwrap();
    for (table, rows) in &backup.tables {
        let sql = format!("DELETE FROM {table}");
        sqlx::query(sqlx::AssertSqlSafe(sql))
            .execute(&mut *transaction)
            .await
            .unwrap();
        insert_rows(&mut transaction, table, rows).await;
    }
    for (sequence, last_value, is_called) in &backup.sequences {
        sqlx::query("SELECT setval($1::regclass, $2, $3)")
            .bind(sequence)
            .bind(last_value)
            .bind(is_called)
            .execute(&mut *transaction)
            .await
            .unwrap();
    }
    transaction.commit().await.unwrap();
}

/// Puts back the rows `backup` holds of each of `tables`, in the order given, beside whatever
/// the database holds now: not a restore, but rows that came back while the rest stayed.
pub async fn bring_back(pool: &PgPool, backup: &Backup, tables: &[&str]) {
    let mut connection = pool.acquire().await.unwrap();
    for table in tables {
        insert_rows(&mut connection, table, &backup.rows_of(table)).await;
    }
}

/// Every row of each of `tables`, each table as one JSON array in a fixed order.
pub async fn rows_in(pool: &PgPool, tables: &[&str]) -> Vec<String> {
    let mut rows = Vec::new();
    for table in tables {
        rows.push(rows_of(pool, table, "to_jsonb(t)").await);
    }
    rows
}

/// Every row of `table` as one JSON array in a fixed order, each row read as `row`, an
/// expression over the row `t`.
pub async fn rows_of(pool: &PgPool, table: &str, row: &str) -> String {
    let sql =
        format!("SELECT coalesce(jsonb_agg({row} ORDER BY {row}), '[]')::text FROM {table} t");
    sqlx::query_scalar(sqlx::AssertSqlSafe(sql))
        .fetch_one(pool)
        .await
        .unwrap()
}

/// Inserts into `table` the rows of `rows`, a JSON array of `to_jsonb` rows. Generated columns,
/// such as a **Problem's** `search`, are left for the database to compute, as `pg_restore`
/// leaves them.
async fn insert_rows(connection: &mut PgConnection, table: &str, rows: &str) {
    let columns: String = sqlx::query_scalar(
        "SELECT string_agg(quote_ident(attname), ', ' ORDER BY attnum) FROM pg_attribute
         WHERE attrelid = $1::regclass AND attnum > 0 AND NOT attisdropped
           AND attgenerated = ''",
    )
    .bind(table)
    .fetch_one(&mut *connection)
    .await
    .unwrap();
    let sql = format!(
        "INSERT INTO {table} ({columns})
         SELECT {columns} FROM jsonb_populate_recordset(null::{table}, $1::jsonb)"
    );
    sqlx::query(sqlx::AssertSqlSafe(sql))
        .bind(rows)
        .execute(&mut *connection)
        .await
        .unwrap();
}
