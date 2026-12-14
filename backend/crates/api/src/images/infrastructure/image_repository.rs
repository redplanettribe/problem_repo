use domain::images::application::{ImageRepository, NotAdded};
use domain::images::{IMAGES_PER_PROBLEM_MAX, NewImage};
use domain::members::MemberId;
use domain::members::application::RepositoryError;
use sqlx::{PgConnection, PgPool};
use time::OffsetDateTime;
use uuid::Uuid;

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
        judged(&mut connection, number, member_id, Lock::None)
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
    ) -> Result<Result<(), NotAdded>, RepositoryError> {
        let add = async {
            let mut transaction = self.pool.begin().await?;
            // Locking the Problem's row serialises the uploads to it, so two at once cannot
            // make four, and makes a hide or a removal wait for the Image.
            let problem_id = match judged(&mut transaction, number, added_by, Lock::Problem).await?
            {
                Ok(problem_id) => problem_id,
                Err(refused) => return Ok(Err(refused)),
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
            Ok(Ok(()))
        };
        add.await.map_err(failed)
    }
}

/// Whether the **Problem's** row is locked while it is judged.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Lock {
    None,
    Problem,
}

/// The id of the **Problem** numbered `number`, if `member_id` may add an **Image** to it: they
/// posted it, it is not **Hidden** and it holds fewer than `IMAGES_PER_PROBLEM_MAX`.
async fn judged(
    connection: &mut PgConnection,
    number: i64,
    member_id: MemberId,
    lock: Lock,
) -> Result<Result<Uuid, NotAdded>, sqlx::Error> {
    // Someone else's Problem is not locked: it is answered as no Problem, whoever can see it.
    let problem = if lock == Lock::Problem {
        sqlx::query!(
            r#"SELECT id, hidden_at IS NOT NULL AS "hidden!" FROM problems
               WHERE number = $1 AND posted_by = $2
               FOR UPDATE"#,
            number,
            member_id.as_uuid(),
        )
        .fetch_optional(&mut *connection)
        .await?
        .map(|problem| (problem.id, problem.hidden))
    } else {
        sqlx::query!(
            r#"SELECT id, hidden_at IS NOT NULL AS "hidden!" FROM problems
               WHERE number = $1 AND posted_by = $2"#,
            number,
            member_id.as_uuid(),
        )
        .fetch_optional(&mut *connection)
        .await?
        .map(|problem| (problem.id, problem.hidden))
    };
    let Some((problem_id, hidden)) = problem else {
        return Ok(Err(NotAdded::NoProblem));
    };
    if hidden {
        return Ok(Err(NotAdded::Hidden));
    }
    let held = sqlx::query_scalar!(
        r#"SELECT count(*) AS "held!" FROM problem_images WHERE problem_id = $1"#,
        problem_id,
    )
    .fetch_one(&mut *connection)
    .await?;
    if usize::try_from(held).unwrap_or(usize::MAX) >= IMAGES_PER_PROBLEM_MAX {
        return Ok(Err(NotAdded::Full));
    }
    Ok(Ok(problem_id))
}

fn failed(error: sqlx::Error) -> RepositoryError {
    tracing::error!(%error, "cannot add the Image");
    RepositoryError
}
