use domain::members::application::RepositoryError;
use domain::problems::Hiding;
use domain::problems::application::{ProblemRepository, ProblemState};
use domain::reports::ReportReason;
use sqlx::PgPool;

/// The **Problems** in Postgres, for the writes a use case makes. It reads `problems`
/// directly, not through `visible_problems!`, since a **Hidden** **Problem** is one it must
/// find.
pub struct PgProblemRepository<'a> {
    pool: &'a PgPool,
}

impl<'a> PgProblemRepository<'a> {
    /// The repository over `pool`.
    #[must_use]
    pub const fn new(pool: &'a PgPool) -> Self {
        Self { pool }
    }
}

impl ProblemRepository for PgProblemRepository<'_> {
    async fn state(&self, number: i64) -> Result<Option<ProblemState>, RepositoryError> {
        let row = sqlx::query!(
            "SELECT hidden_at, hidden_reason, hidden_note FROM problems WHERE number = $1",
            number,
        )
        .fetch_optional(self.pool)
        .await
        .map_err(failed("read whether the Problem is Hidden"))?;
        let Some(row) = row else {
            return Ok(None);
        };
        let Some(hidden_at) = row.hidden_at else {
            return Ok(Some(ProblemState::Shown));
        };
        // The schema holds a reason on every Hidden Problem, and only one of the four.
        let reason = row
            .hidden_reason
            .as_deref()
            .and_then(ReportReason::from_name)
            .ok_or_else(|| {
                tracing::error!(number, "a Hidden Problem has no reason the site knows");
                RepositoryError
            })?;
        Ok(Some(ProblemState::Hidden(Hiding::from_storage(
            reason,
            row.hidden_note,
            hidden_at,
        ))))
    }

    async fn hide(&self, number: i64, hiding: &Hiding) -> Result<bool, RepositoryError> {
        let hidden = sqlx::query!(
            "UPDATE problems SET hidden_at = $2, hidden_reason = $3, hidden_note = $4
             WHERE number = $1 AND hidden_at IS NULL",
            number,
            hiding.hidden_at(),
            hiding.reason().name(),
            hiding.note(),
        )
        .execute(self.pool)
        .await
        .map_err(failed("hide the Problem"))?;
        Ok(hidden.rows_affected() == 1)
    }

    async fn unhide(&self, number: i64) -> Result<bool, RepositoryError> {
        let shown = sqlx::query!(
            "UPDATE problems SET hidden_at = NULL, hidden_reason = NULL, hidden_note = NULL
             WHERE number = $1 AND hidden_at IS NOT NULL",
            number,
        )
        .execute(self.pool)
        .await
        .map_err(failed("show the Problem again"))?;
        Ok(shown.rows_affected() == 1)
    }
}

/// Logs why storage failed, since the use case is told only that it did.
fn failed(action: &'static str) -> impl FnOnce(sqlx::Error) -> RepositoryError {
    move |error| {
        tracing::error!(%error, "cannot {action}");
        RepositoryError
    }
}
