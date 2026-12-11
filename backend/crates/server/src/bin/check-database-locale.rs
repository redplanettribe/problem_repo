//! The `check-database-locale` binary: fails unless the database server at `DATABASE_URL` has
//! production's encoding and locale, `UTF8` and `C` (ADR 0023). `just check-backend` runs it
//! before the tests, which would otherwise pass on a server where `lower()` folds what
//! production's leaves alone.

use anyhow::{Context, bail};
use sqlx::{Connection, PgConnection};

/// What `pg_database` records of one database's encoding and locale.
#[derive(Debug, sqlx::FromRow)]
struct DatabaseLocale {
    name: String,
    encoding: String,
    collate: String,
    ctype: String,
}

/// Production's, as its `pg_database` reports them.
const ENCODING: &str = "UTF8";
const LOCALE: &str = "C";

impl DatabaseLocale {
    fn has_productions_locale(&self) -> bool {
        self.encoding == ENCODING && self.collate == LOCALE && self.ctype == LOCALE
    }
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let database_url = std::env::var("DATABASE_URL").context("DATABASE_URL is not set")?;
    let mut connection = PgConnection::connect(&database_url)
        .await
        .context("cannot connect to the database")?;
    // `template1` is what the databases `sqlx::test` and `just gen` create are copied from.
    // `pg_database` and not `current_setting('lc_ctype')`, a setting PostgreSQL removed.
    let databases: Vec<DatabaseLocale> = sqlx::query_as(
        "SELECT datname::text AS name, pg_encoding_to_char(encoding)::text AS encoding, \
             datcollate::text AS collate, datctype::text AS ctype \
         FROM pg_database \
         WHERE datname IN (current_database(), 'template1') \
         ORDER BY datname",
    )
    .fetch_all(&mut connection)
    .await
    .context("cannot read pg_database")?;
    connection.close().await.ok();
    check(&databases)
}

fn check(databases: &[DatabaseLocale]) -> anyhow::Result<()> {
    if databases.is_empty() {
        bail!("pg_database lists neither the current database nor template1");
    }
    let mismatches: Vec<String> = databases
        .iter()
        .filter(|database| !database.has_productions_locale())
        .map(|database| {
            format!(
                "{} has encoding {}, collate {} and ctype {}",
                database.name, database.encoding, database.collate, database.ctype
            )
        })
        .collect();
    if mismatches.is_empty() {
        return Ok(());
    }
    bail!(
        "the database server is not in production's locale (encoding {ENCODING}, collate \
         {LOCALE}, ctype {LOCALE}): {}. Locally, run `just db-reset` to create it again; it erases the local data. In CI, \
         the Postgres service has lost its POSTGRES_INITDB_ARGS.",
        mismatches.join("; ")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn database(name: &str, encoding: &str, collate: &str, ctype: &str) -> DatabaseLocale {
        DatabaseLocale {
            name: name.to_owned(),
            encoding: encoding.to_owned(),
            collate: collate.to_owned(),
            ctype: ctype.to_owned(),
        }
    }

    /// What the check says when it refuses; panics when it passes.
    fn refusal(databases: &[DatabaseLocale]) -> String {
        match check(databases) {
            Ok(()) => panic!("the check passed"),
            Err(error) => error.to_string(),
        }
    }

    #[test]
    fn a_server_with_productions_locale_passes() {
        let databases = [
            database("problem_repo", "UTF8", "C", "C"),
            database("template1", "UTF8", "C", "C"),
        ];

        assert!(check(&databases).is_ok());
    }

    #[test]
    fn another_locale_is_refused_by_name_with_the_way_out() {
        let databases = [
            database("problem_repo", "UTF8", "en_US.utf8", "en_US.utf8"),
            database("template1", "UTF8", "en_US.utf8", "en_US.utf8"),
        ];

        let message = refusal(&databases);

        assert!(message.contains("problem_repo"), "{message}");
        assert!(message.contains("en_US.utf8"), "{message}");
        assert!(message.contains("just db-reset"), "{message}");
    }

    #[test]
    fn the_c_locale_in_another_encoding_is_refused() {
        let databases = [database("template1", "SQL_ASCII", "C", "C")];

        assert!(refusal(&databases).contains("SQL_ASCII"));
    }

    #[test]
    fn only_the_databases_that_differ_are_named() {
        let databases = [
            database("problem_repo", "UTF8", "C", "C"),
            database("template1", "UTF8", "en_US.utf8", "en_US.utf8"),
        ];

        let message = refusal(&databases);

        assert!(message.contains("template1"), "{message}");
        assert!(!message.contains("problem_repo"), "{message}");
    }

    #[test]
    fn a_server_that_reports_no_database_is_refused() {
        assert!(check(&[]).is_err());
    }
}
