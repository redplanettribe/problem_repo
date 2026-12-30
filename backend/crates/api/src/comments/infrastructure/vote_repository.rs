use domain::comments::application::CommentVoteRepository;
use domain::members::MemberId;
use domain::members::application::RepositoryError;
use domain::problems::application::Voting;
use sqlx::PgPool;
use time::OffsetDateTime;

use super::comment_repository::{lock_member, lock_post, place_of};

/// The **Votes** on **Comments** in Postgres. Each write finds the **Comment** among those anyone can
/// read: one with a text, not **Hidden**, under a **Post** that is not. It reads the rows directly,
/// not through `visible_comments!`, which also finds a **Hidden** one for the **Member** it is
/// **posted by**, whose **Vote** it takes no more than anyone's.
pub struct PgCommentVoteRepository<'a> {
    pool: &'a PgPool,
}

impl<'a> PgCommentVoteRepository<'a> {
    /// The repository over `pool`.
    #[must_use]
    pub const fn new(pool: &'a PgPool) -> Self {
        Self { pool }
    }
}

impl CommentVoteRepository for PgCommentVoteRepository<'_> {
    async fn cast(
        &self,
        number: i64,
        member_id: MemberId,
        cast_at: OffsetDateTime,
    ) -> Result<Voting<()>, RepositoryError> {
        let cast = async {
            let mut transaction = self.pool.begin().await?;
            // The Member, the Post, then the Comment: the order of every write on Comments
            // (spec #480), so that this and a removal never deadlock.
            if !lock_member(&mut transaction, member_id).await? {
                return Ok(Voting::NoMember);
            }
            let Some((post, _)) = place_of(&mut transaction, number).await? else {
                return Ok(Voting::NotFound);
            };
            let post = lock_post(&mut transaction, post).await?;
            if post.is_none_or(|post| post.hidden) {
                return Ok(Voting::NotFound);
            }
            // A removal or a hide under way is waited for, and the conditions are then judged on the
            // row it left: a placeholder's row stays, so the reference would not refuse the Vote.
            // Shared, so two Votes on one Comment do not wait for each other.
            let comment = sqlx::query_scalar!(
                "SELECT id FROM comments
                 WHERE number = $1 AND text IS NOT NULL AND hidden_at IS NULL
                 FOR SHARE",
                number,
            )
            .fetch_optional(&mut *transaction)
            .await?;
            let Some(comment_id) = comment else {
                return Ok(Voting::NotFound);
            };
            // A Vote already held is left as it was, `cast_at` included.
            sqlx::query!(
                "INSERT INTO comment_votes (comment_id, member_id, cast_at) VALUES ($1, $2, $3)
                 ON CONFLICT (comment_id, member_id) DO NOTHING",
                comment_id,
                member_id.as_uuid(),
                cast_at,
            )
            .execute(&mut *transaction)
            .await?;
            transaction.commit().await?;
            Ok(Voting::Done(()))
        };
        cast.await.map_err(|error: sqlx::Error| {
            tracing::error!(%error, "cannot cast the Vote on the Comment");
            RepositoryError
        })
    }

    async fn withdraw(
        &self,
        number: i64,
        member_id: MemberId,
    ) -> Result<Voting<()>, RepositoryError> {
        let found = sqlx::query!(
            r#"WITH comment AS (
                   SELECT id FROM comments
                   WHERE number = $1 AND text IS NOT NULL AND hidden_at IS NULL
                     AND (EXISTS (SELECT 1 FROM problems
                                  WHERE problems.id = comments.problem_id
                                    AND problems.hidden_at IS NULL)
                          OR EXISTS (SELECT 1 FROM solutions
                                     WHERE solutions.id = comments.solution_id
                                       AND solutions.hidden_at IS NULL))
               ), withdrawn AS (
                   DELETE FROM comment_votes USING comment
                   WHERE comment_votes.comment_id = comment.id AND comment_votes.member_id = $2
               )
               SELECT EXISTS (SELECT 1 FROM comment) AS "comment_exists!",
                      EXISTS (SELECT 1 FROM members WHERE id = $2) AS "member_exists!""#,
            number,
            member_id.as_uuid(),
        )
        .fetch_one(self.pool)
        .await
        .map_err(|error| {
            tracing::error!(%error, "cannot withdraw the Vote on the Comment");
            RepositoryError
        })?;
        Ok(match (found.member_exists, found.comment_exists) {
            (false, _) => Voting::NoMember,
            (true, false) => Voting::NotFound,
            (true, true) => Voting::Done(()),
        })
    }

    async fn delete_on_placeholders(&self) -> Result<(), RepositoryError> {
        // Locked in the order of their key, as a removal and a leave that removes the Comments lock
        // those they delete, so that neither deadlocks with this.
        sqlx::query!(
            "WITH on_placeholders AS (
                 SELECT comment_id, member_id FROM comment_votes
                 WHERE EXISTS (SELECT 1 FROM comments
                               WHERE comments.id = comment_votes.comment_id
                                 AND comments.text IS NULL)
                 ORDER BY comment_id, member_id FOR UPDATE
             )
             DELETE FROM comment_votes USING on_placeholders
             WHERE comment_votes.comment_id = on_placeholders.comment_id
               AND comment_votes.member_id = on_placeholders.member_id",
        )
        .execute(self.pool)
        .await
        .map_err(|error| {
            tracing::error!(%error, "cannot delete the Votes on placeholders");
            RepositoryError
        })?;
        Ok(())
    }
}
