use domain::images::application::ImageRepository;
use domain::images::{NewImage, NotAdded, judge_adding};
use domain::members::MemberId;
use domain::members::application::RepositoryError;
use domain::problems::{CapsInForce, PostingCap};
use sqlx::{PgConnection, PgPool};
use time::OffsetDateTime;
use uuid::Uuid;

use super::upload_log::CountedUploads;

/// The **Images** of **Problems** in Postgres, and the log of uploads, for the writes a use
/// case makes. It reads `problems` directly, since a **Hidden** **Problem** is one it must find
/// to refuse it.
pub struct PgImageRepository<'a> {
    pool: &'a PgPool,
}

impl<'a> PgImageRepository<'a> {
    /// The repository over `pool`.
    #[must_use]
    pub const fn new(pool: &'a PgPool) -> Self {
        Self { pool }
    }
}

impl ImageRepository for PgImageRepository<'_> {
    async fn may_add(
        &self,
        number: i64,
        member_id: MemberId,
    ) -> Result<Result<(), NotAdded>, RepositoryError> {
        let mut connection = self.pool.acquire().await.map_err(failed)?;
        judged(&mut connection, number, member_id)
            .await
            .map(|judged| judged.map(|_| ()))
            .map_err(failed)
    }

    async fn add(
        &self,
        number: i64,
        added_by: MemberId,
        image: &NewImage,
        added_at: OffsetDateTime,
        caps: &CapsInForce,
    ) -> Result<Result<Option<PostingCap>, NotAdded>, RepositoryError> {
        let add = async {
            let mut transaction = self.pool.begin().await?;
            // Locking the Member's row serialises their uploads, so two at once to two of
            // their Problems cannot step over their daily cap, and a Member leaving waits too;
            // it is taken before the Problem's, in the order an edit takes them. Other
            // Members' uploads are not locked out, so the site-wide caps may overshoot by a few.
            if !lock_member(&mut transaction, added_by).await? {
                return Ok(Err(NotAdded::NoProblem));
            }
            // Locking the Problem's row serialises the uploads to it, so two at once cannot
            // make four, and makes a hide or a removal wait for the Image.
            let problem_id = match judged(&mut transaction, number, added_by).await? {
                Ok(problem_id) => problem_id,
                Err(refused) => return Ok(Err(refused)),
            };
            let counted =
                CountedUploads::read(&mut transaction, added_by, caps.counted_after()).await?;
            let fills_site_cap = match caps.judge(counted.of_images()) {
                Ok(fills_site_cap) => fills_site_cap,
                Err(reached) => return Ok(Err(NotAdded::CapReached(reached))),
            };
            sqlx::query!(
                "INSERT INTO problem_images (key, problem_id, description, width, height, added_at)
                 VALUES ($1, $2, $3, $4, $5, $6)",
                image.key.as_str(),
                problem_id,
                image.description.as_deref(),
                i64::from(image.width),
                i64::from(image.height),
                added_at,
            )
            .execute(&mut *transaction)
            .await?;
            sqlx::query!(
                "INSERT INTO picture_uploads (kind, member_id, uploaded_at)
                 VALUES ('image', $1, $2)",
                added_by.as_uuid(),
                added_at,
            )
            .execute(&mut *transaction)
            .await?;
            // As an edit marks it: the Problem is no longer as first posted.
            sqlx::query!(
                "UPDATE problems SET edited_at = $2, updated_at = $2 WHERE id = $1",
                problem_id,
                added_at,
            )
            .execute(&mut *transaction)
            .await?;
            transaction.commit().await?;
            Ok(Ok(fills_site_cap))
        };
        add.await.map_err(failed)
    }
}

/// The id of the **Problem** numbered `number`, if `member_id` may add an **Image** to it: they
/// posted it, and [`judge_adding`] lets one more in. The row is locked until the end of the
/// transaction `connection` is in, if any; outside one the lock ends with the statement.
async fn judged(
    connection: &mut PgConnection,
    number: i64,
    member_id: MemberId,
) -> Result<Result<Uuid, NotAdded>, sqlx::Error> {
    // Someone else's Problem is not locked: it is answered as no Problem, whoever can see it.
    let problem = sqlx::query!(
        r#"SELECT id, hidden_at IS NOT NULL AS "hidden!",
               (SELECT count(*) FROM problem_images WHERE problem_id = problems.id) AS "held!"
           FROM problems
           WHERE number = $1 AND posted_by = $2
           FOR UPDATE"#,
        number,
        member_id.as_uuid(),
    )
    .fetch_optional(&mut *connection)
    .await?;
    let Some(problem) = problem else {
        return Ok(Err(NotAdded::NoProblem));
    };
    let held = usize::try_from(problem.held).unwrap_or(usize::MAX);
    Ok(judge_adding(problem.hidden, held).map(|()| problem.id))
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

fn failed(error: sqlx::Error) -> RepositoryError {
    tracing::error!(%error, "cannot add the Image");
    RepositoryError
}
