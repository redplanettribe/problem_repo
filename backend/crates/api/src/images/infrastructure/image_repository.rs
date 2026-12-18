use domain::images::application::{DroppedPictures, HeldPictures, ImageRepository};
use domain::images::{ImageKey, NewImage, NotAdded, judge_adding};
use domain::members::application::RepositoryError;
use domain::members::{AvatarKey, MemberId};
use domain::problems::{CapsInForce, PostId, PostKind, PostNumber, PostingCap};
use sqlx::{PgConnection, PgPool};
use time::OffsetDateTime;
use uuid::Uuid;

use super::upload_log::{UploadKind, judge_upload, log_upload};

/// The **Images** of **Problems** and of **Solutions** in Postgres, in the one table
/// `problem_images` (ADR 0024), and the log of uploads, for the writes a use case makes: adding
/// an **Image**, deleting one, a maintainer erasing one, the hourly cleanup, and reconciling
/// the rows with the store after a restore. It reads `problems` and `solutions` directly, since
/// a **Hidden** post is one it must find to refuse it, and `members` for the **Avatars** the
/// cleanup keeps and reconciling clears.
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
        post: PostNumber,
        member_id: MemberId,
    ) -> Result<Result<(), NotAdded>, RepositoryError> {
        let mut connection = self.pool.acquire().await.map_err(failed)?;
        judged(&mut connection, post, member_id)
            .await
            .map(|judged| judged.map(|_| ()))
            .map_err(failed)
    }

    async fn add(
        &self,
        post: PostNumber,
        added_by: MemberId,
        image: &NewImage,
        added_at: OffsetDateTime,
        caps: &CapsInForce,
    ) -> Result<Result<Option<PostingCap>, NotAdded>, RepositoryError> {
        let add = async {
            let mut transaction = self.pool.begin().await?;
            // Locking the Member's row serialises their uploads, so two at once to two of
            // their posts, of either kind, cannot step over their daily cap, and a Member
            // leaving waits too; it is taken before the post's, in the order an edit takes them.
            // Other Members' uploads are not locked out, so the site-wide caps may overshoot by
            // a few.
            if !lock_member(&mut transaction, added_by).await? {
                return Ok(Err(NotAdded::NoPost));
            }
            // Locking the post's row serialises the uploads to it, so two at once cannot make
            // four, and makes a hide or a removal wait for the Image.
            let post = match judged(&mut transaction, post, added_by).await? {
                Ok(post) => post,
                Err(refused) => return Ok(Err(refused)),
            };
            let judged = judge_upload(&mut transaction, UploadKind::Image, added_by, caps).await?;
            let fills_site_cap = match judged {
                Ok(fills_site_cap) => fills_site_cap,
                Err(reached) => return Ok(Err(NotAdded::CapReached(reached))),
            };
            // Exactly one of the two columns names the post, as the table's check asks.
            let (problem_id, solution_id) = match post.kind {
                PostKind::Problem => (Some(post.id), None),
                PostKind::Solution => (None, Some(post.id)),
            };
            sqlx::query!(
                "INSERT INTO problem_images
                     (key, problem_id, solution_id, description, width, height, added_at)
                 VALUES ($1, $2, $3, $4, $5, $6, $7)",
                image.key.as_str(),
                problem_id,
                solution_id,
                image.description.as_deref(),
                i64::from(image.width),
                i64::from(image.height),
                added_at,
            )
            .execute(&mut *transaction)
            .await?;
            // One log for both kinds of post, so the caps count them together.
            log_upload(&mut transaction, UploadKind::Image, added_by, added_at).await?;
            mark_edited(&mut transaction, post, added_at).await?;
            transaction.commit().await?;
            Ok(Ok(fills_site_cap))
        };
        add.await.map_err(failed)
    }

    async fn delete(
        &self,
        post: PostNumber,
        key: &ImageKey,
        member_id: MemberId,
        deleted_at: OffsetDateTime,
    ) -> Result<bool, RepositoryError> {
        let delete = async {
            let mut transaction = self.pool.begin().await?;
            // Locking the post's row, Hidden or not, makes an upload to it, an edit, a hide or
            // a removal wait for the deletion, and a departure too, which clears `posted_by`
            // first. Someone else's post, and one posted by nobody, is not found.
            let Some(post) = lock_posted_by(&mut transaction, post, member_id).await? else {
                return Ok(false);
            };
            // The upload log is not touched: a deleted Image still counts toward the caps.
            let deleted = match post.kind {
                PostKind::Problem => {
                    sqlx::query!(
                        "DELETE FROM problem_images WHERE problem_id = $1 AND key = $2",
                        post.id,
                        key.as_str(),
                    )
                    .execute(&mut *transaction)
                    .await?
                }
                PostKind::Solution => {
                    sqlx::query!(
                        "DELETE FROM problem_images WHERE solution_id = $1 AND key = $2",
                        post.id,
                        key.as_str(),
                    )
                    .execute(&mut *transaction)
                    .await?
                }
            }
            .rows_affected();
            if deleted == 0 {
                return Ok(false);
            }
            mark_edited(&mut transaction, post, deleted_at).await?;
            transaction.commit().await?;
            Ok(true)
        };
        delete.await.map_err(|error: sqlx::Error| {
            tracing::error!(%error, "cannot delete the Image");
            RepositoryError
        })
    }

    async fn erase(&self, key: &ImageKey) -> Result<Option<PostNumber>, RepositoryError> {
        // One statement, and no lock on the post: nothing about it changes, as the edit mark
        // is not set, and one Image fewer can never step over a limit an add judges under it.
        let erased = sqlx::query!(
            r#"DELETE FROM problem_images
                WHERE key = $1
            RETURNING (SELECT number FROM problems
                        WHERE problems.id = problem_images.problem_id) AS "problem?",
                      (SELECT number FROM solutions
                        WHERE solutions.id = problem_images.solution_id) AS "solution?""#,
            key.as_str(),
        )
        .fetch_optional(self.pool)
        .await;
        // Exactly one of the two is there, as the table's check asks.
        erased
            .map(|row| {
                row.and_then(|row| {
                    let problem = row.problem.map(PostNumber::problem);
                    problem.or(row.solution.map(PostNumber::solution))
                })
            })
            .map_err(|error| {
                tracing::error!(%error, "cannot erase the Image");
                RepositoryError
            })
    }

    async fn held_pictures(&self) -> Result<HeldPictures, RepositoryError> {
        let read = async {
            // Every row of the table, whichever kind of post it names.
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
            // Each row names one post, so the count of each column is the Images of its kind.
            let images = sqlx::query!(
                r#"WITH dropped AS (
                       DELETE FROM problem_images WHERE key = ANY($1::text[])
                       RETURNING problem_id, solution_id
                   )
                   SELECT count(problem_id) AS "of_problems!",
                          count(solution_id) AS "of_solutions!"
                     FROM dropped"#,
                &images as &[&str],
            )
            .fetch_one(&mut *transaction)
            .await?;
            let avatars = sqlx::query!(
                "UPDATE members SET avatar_key = NULL WHERE avatar_key = ANY($1::text[])",
                &avatars as &[&str],
            )
            .execute(&mut *transaction)
            .await?
            .rows_affected();
            transaction.commit().await?;
            Ok(DroppedPictures {
                images_of_problems: usize::try_from(images.of_problems).unwrap_or(usize::MAX),
                images_of_solutions: usize::try_from(images.of_solutions).unwrap_or(usize::MAX),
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

/// A post as an add judges it: its id, whether it is **Hidden** and how many **Images** it
/// holds.
struct JudgedPost {
    id: Uuid,
    hidden: bool,
    held: i64,
}

/// `post` by its id, if `member_id` may add an **Image** to it: they posted it, and
/// [`judge_adding`] lets one more in. The row is locked until the end of the transaction
/// `connection` is in, if any; outside one the lock ends with the statement.
async fn judged(
    connection: &mut PgConnection,
    post: PostNumber,
    member_id: MemberId,
) -> Result<Result<PostId, NotAdded>, sqlx::Error> {
    // Someone else's post is not locked: it is answered as no post, whoever can see it.
    let found = match post.kind {
        PostKind::Problem => {
            sqlx::query_as!(
                JudgedPost,
                r#"SELECT id, hidden_at IS NOT NULL AS "hidden!",
                       (SELECT count(*) FROM problem_images
                         WHERE problem_id = problems.id) AS "held!"
                   FROM problems
                   WHERE number = $1 AND posted_by = $2
                   FOR UPDATE"#,
                post.number,
                member_id.as_uuid(),
            )
            .fetch_optional(&mut *connection)
            .await?
        }
        PostKind::Solution => {
            sqlx::query_as!(
                JudgedPost,
                r#"SELECT id, hidden_at IS NOT NULL AS "hidden!",
                       (SELECT count(*) FROM problem_images
                         WHERE solution_id = solutions.id) AS "held!"
                   FROM solutions
                   WHERE number = $1 AND posted_by = $2
                   FOR UPDATE"#,
                post.number,
                member_id.as_uuid(),
            )
            .fetch_optional(&mut *connection)
            .await?
        }
    };
    let Some(found) = found else {
        return Ok(Err(NotAdded::NoPost));
    };
    let held = usize::try_from(found.held).unwrap_or(usize::MAX);
    let id = PostId {
        kind: post.kind,
        id: found.id,
    };
    Ok(judge_adding(found.hidden, held).map(|()| id))
}

/// Locks `post` until the transaction ends, if `member_id` posted it, **Hidden** or not, and
/// answers it by its id.
async fn lock_posted_by(
    connection: &mut PgConnection,
    post: PostNumber,
    member_id: MemberId,
) -> Result<Option<PostId>, sqlx::Error> {
    let id = match post.kind {
        PostKind::Problem => {
            sqlx::query_scalar!(
                "SELECT id FROM problems WHERE number = $1 AND posted_by = $2 FOR UPDATE",
                post.number,
                member_id.as_uuid(),
            )
            .fetch_optional(connection)
            .await?
        }
        PostKind::Solution => {
            sqlx::query_scalar!(
                "SELECT id FROM solutions WHERE number = $1 AND posted_by = $2 FOR UPDATE",
                post.number,
                member_id.as_uuid(),
            )
            .fetch_optional(connection)
            .await?
        }
    };
    Ok(id.map(|id| PostId {
        kind: post.kind,
        id,
    }))
}

/// Sets the edit mark of `post` at `at`, as an edit of its kind marks it: the post is no longer
/// as first posted.
async fn mark_edited(
    connection: &mut PgConnection,
    post: PostId,
    at: OffsetDateTime,
) -> Result<(), sqlx::Error> {
    match post.kind {
        PostKind::Problem => {
            sqlx::query!(
                "UPDATE problems SET edited_at = $2, updated_at = $2 WHERE id = $1",
                post.id,
                at,
            )
            .execute(connection)
            .await?;
        }
        PostKind::Solution => {
            sqlx::query!(
                "UPDATE solutions SET edited_at = $2, updated_at = $2 WHERE id = $1",
                post.id,
                at,
            )
            .execute(connection)
            .await?;
        }
    }
    Ok(())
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
