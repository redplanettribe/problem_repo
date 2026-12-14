use domain::images::application::{DroppedPictures, HeldPictures, ImageRepository};
use domain::images::{ImageKey, NewImage, NotAdded, judge_adding};
use domain::members::application::RepositoryError;
use domain::members::{AvatarKey, MemberId};
use domain::problems::{CapsInForce, PostingCap};
use sqlx::{PgConnection, PgPool};
use time::OffsetDateTime;
use uuid::Uuid;

use super::upload_log::{UploadKind, judge_upload, log_upload};

/// The **Images** of **Problems** in Postgres, and the log of uploads, for the writes a use
/// case makes: adding an **Image**, deleting one, a maintainer erasing one, the hourly
/// cleanup, and reconciling the rows with the store after a restore. It reads `problems`
/// directly, since a **Hidden** **Problem** is one it must find to refuse it, and `members` for
/// the **Avatars** the cleanup keeps and reconciling clears.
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
            let judged = judge_upload(&mut transaction, UploadKind::Image, added_by, caps).await?;
            let fills_site_cap = match judged {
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
            log_upload(&mut transaction, UploadKind::Image, added_by, added_at).await?;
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

    async fn delete(
        &self,
        number: i64,
        key: &ImageKey,
        member_id: MemberId,
        deleted_at: OffsetDateTime,
    ) -> Result<bool, RepositoryError> {
        let delete = async {
            let mut transaction = self.pool.begin().await?;
            // Locking the Problem's row, Hidden or not, makes an upload to it, an edit, a hide
            // or a removal wait for the deletion, and a departure too, which clears
            // `posted_by` first. Someone else's Problem, and one posted by nobody, is not found.
            let problem_id = sqlx::query_scalar!(
                "SELECT id FROM problems WHERE number = $1 AND posted_by = $2 FOR UPDATE",
                number,
                member_id.as_uuid(),
            )
            .fetch_optional(&mut *transaction)
            .await?;
            let Some(problem_id) = problem_id else {
                return Ok(false);
            };
            // The upload log is not touched: a deleted Image still counts toward the caps.
            let deleted = sqlx::query!(
                "DELETE FROM problem_images WHERE problem_id = $1 AND key = $2",
                problem_id,
                key.as_str(),
            )
            .execute(&mut *transaction)
            .await?
            .rows_affected();
            if deleted == 0 {
                return Ok(false);
            }
            // As an edit marks it: the Problem is no longer as first posted.
            sqlx::query!(
                "UPDATE problems SET edited_at = $2, updated_at = $2 WHERE id = $1",
                problem_id,
                deleted_at,
            )
            .execute(&mut *transaction)
            .await?;
            transaction.commit().await?;
            Ok(true)
        };
        delete.await.map_err(|error: sqlx::Error| {
            tracing::error!(%error, "cannot delete the Image");
            RepositoryError
        })
    }

    async fn erase(&self, key: &ImageKey) -> Result<Option<i64>, RepositoryError> {
        // One statement, and no lock on the Problem: nothing about it changes, as the edit mark
        // is not set, and one Image fewer can never step over a limit an add judges under it.
        sqlx::query_scalar!(
            "DELETE FROM problem_images
              USING problems
              WHERE problem_images.key = $1 AND problems.id = problem_images.problem_id
          RETURNING problems.number",
            key.as_str(),
        )
        .fetch_optional(self.pool)
        .await
        .map_err(|error| {
            tracing::error!(%error, "cannot erase the Image");
            RepositoryError
        })
    }

    async fn held_pictures(&self) -> Result<HeldPictures, RepositoryError> {
        let read = async {
            let images = sqlx::query_scalar!("SELECT key FROM problem_images")
                .fetch_all(self.pool)
                .await?;
            let avatars = sqlx::query_scalar!(
                r#"SELECT avatar_key AS "avatar_key!" FROM members WHERE avatar_key IS NOT NULL"#
            )
            .fetch_all(self.pool)
            .await?;
            Ok(HeldPictures {
                images: images
                    .iter()
                    .filter_map(|key| ImageKey::parse(key))
                    .collect(),
                avatars: avatars
                    .iter()
                    .filter_map(|key| AvatarKey::parse(key))
                    .collect(),
            })
        };
        read.await.map_err(|error: sqlx::Error| {
            tracing::error!(%error, "cannot read the pictures rows point at");
            RepositoryError
        })
    }

    async fn drop_pictures(
        &self,
        missing: &HeldPictures,
    ) -> Result<DroppedPictures, RepositoryError> {
        let images: Vec<&str> = missing.images.iter().map(ImageKey::as_str).collect();
        let avatars: Vec<&str> = missing.avatars.iter().map(AvatarKey::as_str).collect();
        let dropped = async {
            // Both or neither, so a refusal halfway leaves the rows as they were.
            let mut transaction = self.pool.begin().await?;
            let images = sqlx::query!(
                "DELETE FROM problem_images WHERE key = ANY($1::text[])",
                &images as &[&str],
            )
            .execute(&mut *transaction)
            .await?
            .rows_affected();
            let avatars = sqlx::query!(
                "UPDATE members SET avatar_key = NULL WHERE avatar_key = ANY($1::text[])",
                &avatars as &[&str],
            )
            .execute(&mut *transaction)
            .await?
            .rows_affected();
            transaction.commit().await?;
            Ok(DroppedPictures {
                images: usize::try_from(images).unwrap_or(usize::MAX),
                avatars: usize::try_from(avatars).unwrap_or(usize::MAX),
            })
        };
        dropped.await.map_err(|error: sqlx::Error| {
            tracing::error!(%error, "cannot drop the rows whose picture is missing");
            RepositoryError
        })
    }

    async fn forget_uploads_before(&self, before: OffsetDateTime) -> Result<(), RepositoryError> {
        sqlx::query!(
            "DELETE FROM picture_uploads WHERE uploaded_at <= $1",
            before
        )
        .execute(self.pool)
        .await
        .map(|_| ())
        .map_err(|error| {
            tracing::error!(%error, "cannot prune the log of uploads");
            RepositoryError
        })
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
