use domain::members::MemberId;
use domain::members::application::RepositoryError;
use domain::problems::application::{
    CountedPosts, EarlierProblem, Posting, ProblemRepository, ProblemState,
};
use domain::problems::{CapsInForce, Hiding, Problem, StoredPosts};
use domain::reports::ReportReason;
use sqlx::{PgConnection, PgPool};
use time::OffsetDateTime;

/// The **Problems** in Postgres, for the writes a use case makes. It reads `problems`
/// directly, not through `visible_problems!`, since a **Hidden** **Problem** is one it must
/// find, and one that counts when a **Member** posts the same Problem again.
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

    async fn post(
        &self,
        problem: &Problem,
        posted_by: MemberId,
        caps: &CapsInForce,
    ) -> Result<Posting, RepositoryError> {
        let post = async {
            let mut transaction = self.pool.begin().await?;
            // Locking the Member's row serialises their posts, so a second one waits here and
            // then sees the first, for the duplicate check and their caps alike; a Member
            // leaving the site waits too, then clears `posted_by` on what this stored. Other
            // Members' posts are not locked out, so the site-wide caps may overshoot by a few.
            if !lock_member(&mut transaction, posted_by).await? {
                return Ok(Posting::NoMember);
            }
            if let Some(earlier) = earlier_post(&mut transaction, problem, posted_by).await? {
                return Ok(Posting::AlreadyPosted(earlier));
            }
            let counted_after = caps.counted_after();
            let across_the_site = posted_after(&mut transaction, counted_after).await?;
            let by_the_member =
                posted_by_member_after(&mut transaction, posted_by, counted_after).await?;
            let stored = StoredPosts {
                across_the_site: &across_the_site,
                by_the_member: &by_the_member,
            };
            let fills_site_cap = match caps.judge(stored) {
                Ok(fills_site_cap) => fills_site_cap,
                Err(reached) => return Ok(Posting::CapReached(reached)),
            };
            let number = insert_problem(&mut transaction, problem, posted_by).await?;
            transaction.commit().await?;
            Ok(Posting::Posted {
                number,
                fills_site_cap,
            })
        };
        post.await.map_err(failed("post the Problem"))
    }

    async fn counted_posts(
        &self,
        member_id: MemberId,
        after: OffsetDateTime,
    ) -> Result<CountedPosts, RepositoryError> {
        let read = async {
            let mut connection = self.pool.acquire().await?;
            Ok(CountedPosts {
                across_the_site: posted_after(&mut connection, after).await?,
                by_the_member: posted_by_member_after(&mut connection, member_id, after).await?,
            })
        };
        read.await
            .map_err(failed("read when the Problems the caps count were posted"))
    }
}

/// Locks the row of the **Member** `member_id` until the transaction ends, and answers whether
/// there is one.
async fn lock_member(
    connection: &mut PgConnection,
    member_id: MemberId,
) -> Result<bool, sqlx::Error> {
    let locked = sqlx::query_scalar!(
        r#"SELECT 1 AS "locked!" FROM members WHERE id = $1 FOR UPDATE"#,
        member_id.as_uuid(),
    )
    .fetch_optional(connection)
    .await?;
    Ok(locked.is_some())
}

/// The latest **Problem** `posted_by` posted with the same title and description as
/// `problem`, as stored, a **Hidden** one included: every stored Problem is still on the site,
/// until a **Removed** one is not (ADR 0022).
async fn earlier_post(
    connection: &mut PgConnection,
    problem: &Problem,
    posted_by: MemberId,
) -> Result<Option<EarlierProblem>, sqlx::Error> {
    let earlier = sqlx::query!(
        "SELECT number, created_at FROM problems
         WHERE posted_by = $1 AND title = $2 AND description = $3
         ORDER BY created_at DESC, id DESC
         LIMIT 1",
        posted_by.as_uuid(),
        problem.title(),
        problem.description(),
    )
    .fetch_optional(connection)
    .await?;
    Ok(earlier.map(|row| EarlierProblem {
        number: row.number,
        posted_at: row.created_at,
    }))
}

/// When each **Problem** stored after `after` was posted, a **Hidden** one included: what
/// the site-wide caps count (ADR 0019).
async fn posted_after(
    connection: &mut PgConnection,
    after: OffsetDateTime,
) -> Result<Vec<OffsetDateTime>, sqlx::Error> {
    sqlx::query_scalar!(
        "SELECT created_at FROM problems WHERE created_at > $1",
        after,
    )
    .fetch_all(connection)
    .await
}

/// When each **Problem** `posted_by` posted after `after` was posted, a **Hidden** one
/// included: what the **Member's** caps count (ADR 0019).
async fn posted_by_member_after(
    connection: &mut PgConnection,
    posted_by: MemberId,
    after: OffsetDateTime,
) -> Result<Vec<OffsetDateTime>, sqlx::Error> {
    sqlx::query_scalar!(
        "SELECT created_at FROM problems WHERE posted_by = $1 AND created_at > $2",
        posted_by.as_uuid(),
        after,
    )
    .fetch_all(connection)
    .await
}

/// Stores `problem` as posted by `posted_by` and answers the number its column's default drew
/// (ADR 0018).
async fn insert_problem(
    connection: &mut PgConnection,
    problem: &Problem,
    posted_by: MemberId,
) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar!(
        "INSERT INTO problems (id, title, description, place, posted_by, created_at, updated_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7)
         RETURNING number",
        problem.id(),
        problem.title(),
        problem.description(),
        problem.place(),
        posted_by.as_uuid(),
        problem.created_at(),
        problem.updated_at(),
    )
    .fetch_one(connection)
    .await
}

/// Logs why storage failed, since the use case is told only that it did.
fn failed(action: &'static str) -> impl FnOnce(sqlx::Error) -> RepositoryError {
    move |error| {
        tracing::error!(%error, "cannot {action}");
        RepositoryError
    }
}
