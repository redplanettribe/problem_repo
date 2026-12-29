use domain::members::application::RepositoryError;
use domain::problems::{PostId, PostKind};
use domain::reports::application::{ReportRepository, ReportsCounted};
use domain::reports::{Report, ReportSubject};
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

    async fn insert_about_post(&self, report: &Report, post: PostId) -> Result<(), sqlx::Error> {
        let (problem_id, solution_id) = match post.kind {
            PostKind::Problem => (Some(post.id), None),
            PostKind::Solution => (None, Some(post.id)),
        };
        sqlx::query!(
            "INSERT INTO reports (problem_id, solution_id, reason, text, reply_address, client,
                                  received_at)
             VALUES ($1, $2, $3, $4, $5, $6, $7)",
            problem_id,
            solution_id,
            report.reason().name(),
            report.text(),
            report.reply_address().map(|address| address.as_str()),
            report.client(),
            report.received_at(),
        )
        .execute(self.pool)
        .await?;
        Ok(())
    }

    /// Stores `report` about the **Comment** with the id `id`, or fails when it was removed
    /// meanwhile. The reference alone would not tell, since a removed **Comment** with **Replies**
    /// leaves its row as a placeholder, which must hold no **Report** (ADR 0022): the lock waits for
    /// a removal under way and reads the row it leaves, and a later one deletes this **Report**.
    async fn insert_about_comment(&self, report: &Report, id: Uuid) -> Result<(), sqlx::Error> {
        let stored = sqlx::query!(
            "INSERT INTO reports (comment_id, reason, text, reply_address, client, received_at)
             SELECT id, $2, $3, $4, $5, $6
             FROM comments WHERE id = $1 AND text IS NOT NULL FOR KEY SHARE",
            id,
            report.reason().name(),
            report.text(),
            report.reply_address().map(|address| address.as_str()),
            report.client(),
            report.received_at(),
        )
        .execute(self.pool)
        .await?;
        if stored.rows_affected() == 0 {
            return Err(sqlx::Error::RowNotFound);
        }
        Ok(())
    }
}

impl ReportRepository for PgReportRepository<'_> {
    async fn has_reported_since(
        &self,
        subject: ReportSubject,
        client: &str,
        after: OffsetDateTime,
    ) -> Result<bool, RepositoryError> {
        // One query per kind of subject: a post's is served by its own index, and a Comment's by that
        // of the client's Reports, which are few.
        match subject {
            ReportSubject::Post(PostId {
                kind: PostKind::Problem,
                id,
            }) => {
                sqlx::query_scalar!(
                    r#"SELECT EXISTS (
                           SELECT FROM reports
                           WHERE problem_id = $1 AND client = $2 AND received_at > $3
                       ) AS "reported!""#,
                    id,
                    client,
                    after,
                )
                .fetch_one(self.pool)
                .await
            }
            ReportSubject::Post(PostId {
                kind: PostKind::Solution,
                id,
            }) => {
                sqlx::query_scalar!(
                    r#"SELECT EXISTS (
                           SELECT FROM reports
                           WHERE solution_id = $1 AND client = $2 AND received_at > $3
                       ) AS "reported!""#,
                    id,
                    client,
                    after,
                )
                .fetch_one(self.pool)
                .await
            }
            ReportSubject::Comment(id) => {
                sqlx::query_scalar!(
                    r#"SELECT EXISTS (
                           SELECT FROM reports
                           WHERE comment_id = $1 AND client = $2 AND received_at > $3
                       ) AS "reported!""#,
                    id,
                    client,
                    after,
                )
                .fetch_one(self.pool)
                .await
            }
        }
        .map_err(failed("count the client's Reports of the same subject"))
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
        match report.subject() {
            ReportSubject::Post(post) => self.insert_about_post(report, post).await,
            ReportSubject::Comment(id) => self.insert_about_comment(report, id).await,
        }
        .map_err(failed("store the Report"))
    }

    async fn clear_clients(
        &self,
        received_at_or_before: OffsetDateTime,
    ) -> Result<(), RepositoryError> {
        sqlx::query!(
            "UPDATE reports SET client = NULL
             WHERE client IS NOT NULL AND received_at <= $1",
            received_at_or_before,
        )
        .execute(self.pool)
        .await
        .map_err(failed("clear the clients of the old Reports"))?;
        Ok(())
    }

    async fn delete_reports(
        &self,
        received_at_or_before: OffsetDateTime,
    ) -> Result<(), RepositoryError> {
        sqlx::query!(
            "DELETE FROM reports WHERE received_at <= $1",
            received_at_or_before,
        )
        .execute(self.pool)
        .await
        .map_err(failed("delete the old Reports"))?;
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
