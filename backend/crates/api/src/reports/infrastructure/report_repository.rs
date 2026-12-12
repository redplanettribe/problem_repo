use domain::members::application::RepositoryError;
use domain::reports::Report;
use domain::reports::application::{ReportRepository, ReportsCounted};
use sqlx::PgPool;
use time::OffsetDateTime;
use uuid::Uuid;

/// The **Reports** in Postgres: one row each, with no **Member** id (spec #202).
pub struct PgReportRepository<'a> {
    pool: &'a PgPool,
}

impl<'a> PgReportRepository<'a> {
    /// The repository over `pool`.
    #[must_use]
    pub const fn new(pool: &'a PgPool) -> Self {
        Self { pool }
    }
}

impl ReportRepository for PgReportRepository<'_> {
    async fn has_reported_since(
        &self,
        problem_id: Uuid,
        client: &str,
        after: OffsetDateTime,
    ) -> Result<bool, RepositoryError> {
        sqlx::query_scalar!(
            r#"SELECT EXISTS (
                   SELECT FROM reports
                   WHERE problem_id = $1 AND client = $2 AND received_at > $3
               ) AS "reported!""#,
            problem_id,
            client,
            after,
        )
        .fetch_one(self.pool)
        .await
        .map_err(failed("count the client's Reports of the Problem"))
    }

    async fn count_received_since(
        &self,
        counted: ReportsCounted<'_>,
        after: OffsetDateTime,
    ) -> Result<u32, RepositoryError> {
        // One query per kind of cap, each served by its own index.
        let count = match counted {
            ReportsCounted::FromClient(client) => {
                sqlx::query_scalar!(
                    r#"SELECT count(*) AS "count!" FROM reports
                       WHERE client = $1 AND received_at > $2"#,
                    client,
                    after,
                )
                .fetch_one(self.pool)
                .await
            }
            ReportsCounted::AcrossTheSite => {
                sqlx::query_scalar!(
                    r#"SELECT count(*) AS "count!" FROM reports WHERE received_at > $1"#,
                    after,
                )
                .fetch_one(self.pool)
                .await
            }
        }
        .map_err(failed("count the Reports a cap counts"))?;
        // A count past u32::MAX is over every cap all the same.
        Ok(u32::try_from(count).unwrap_or(u32::MAX))
    }

    async fn insert(&self, report: &Report) -> Result<(), RepositoryError> {
        sqlx::query!(
            "INSERT INTO reports (problem_id, reason, text, reply_address, client, received_at)
             VALUES ($1, $2, $3, $4, $5, $6)",
            report.problem_id(),
            report.reason().name(),
            report.text(),
            report.reply_address().map(|address| address.as_str()),
            report.client(),
            report.received_at(),
        )
        .execute(self.pool)
        .await
        .map_err(failed("store the Report"))?;
        Ok(())
    }
}

/// Logs why storage failed, since the use case is told only that it did.
fn failed(action: &'static str) -> impl FnOnce(sqlx::Error) -> RepositoryError {
    move |error| {
        tracing::error!(%error, "cannot {action}");
        RepositoryError
    }
}
