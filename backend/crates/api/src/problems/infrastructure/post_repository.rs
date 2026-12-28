use domain::members::application::RepositoryError;
use domain::problems::application::{PostRepository, PostState};
use domain::problems::{Hiding, PostKind, PostNumber};
use sqlx::PgPool;
use time::OffsetDateTime;

use super::removal_records::stored_hiding;
use super::storage::failed;

/// The **Posts** of either kind in Postgres, for what is done alike to both: a maintainer hiding
/// one and showing it again, and the hourly cleanup forgetting who posted the **Removed** ones.
/// Each kind has a table of its own, so each query on it is written once per table, for sqlx to
/// check them all; the records of **Removed** **Posts** share one, `removed_posts`. It reads
/// `problems` and `solutions` directly, not through `visible_problems!` and `visible_solutions!`,
/// since a **Hidden** **Post** is one it must find.
pub struct PgPostRepository<'a> {
    pool: &'a PgPool,
}

impl<'a> PgPostRepository<'a> {
    /// The repository over `pool`.
    #[must_use]
    pub const fn new(pool: &'a PgPool) -> Self {
        Self { pool }
    }
}

/// The columns of a hide, which the tables of both kinds have.
struct HideColumns {
    hidden_at: Option<OffsetDateTime>,
    hidden_reason: Option<String>,
    hidden_note: Option<String>,
}

impl PostRepository for PgPostRepository<'_> {
    async fn state(&self, post: PostNumber) -> Result<Option<PostState>, RepositoryError> {
        let read = async {
            let row = match post.kind {
                PostKind::Problem => sqlx::query_as!(
                    HideColumns,
                    "SELECT hidden_at, hidden_reason, hidden_note FROM problems WHERE number = $1",
                    post.number,
                )
                .fetch_optional(self.pool)
                .await?,
                PostKind::Solution => sqlx::query_as!(
                    HideColumns,
                    "SELECT hidden_at, hidden_reason, hidden_note FROM solutions WHERE number = $1",
                    post.number,
                )
                .fetch_optional(self.pool)
                .await?,
            };
            let Some(row) = row else {
                return Ok(None);
            };
            let hiding = stored_hiding(row.hidden_at, row.hidden_reason, row.hidden_note)?;
            Ok(Some(hiding.map_or(PostState::Shown, PostState::Hidden)))
        };
        read.await.map_err(failed(match post.kind {
            PostKind::Problem => "read whether the Problem is Hidden",
            PostKind::Solution => "read whether the Solution is Hidden",
        }))
    }

    async fn hide(&self, post: PostNumber, hiding: &Hiding) -> Result<bool, RepositoryError> {
        let hidden = match post.kind {
            PostKind::Problem => sqlx::query!(
                "UPDATE problems SET hidden_at = $2, hidden_reason = $3, hidden_note = $4
                 WHERE number = $1 AND hidden_at IS NULL",
                post.number,
                hiding.hidden_at(),
                hiding.reason().name(),
                hiding.note(),
            )
            .execute(self.pool)
            .await
            .map_err(failed("hide the Problem"))?,
            PostKind::Solution => sqlx::query!(
                "UPDATE solutions SET hidden_at = $2, hidden_reason = $3, hidden_note = $4
                 WHERE number = $1 AND hidden_at IS NULL",
                post.number,
                hiding.hidden_at(),
                hiding.reason().name(),
                hiding.note(),
            )
            .execute(self.pool)
            .await
            .map_err(failed("hide the Solution"))?,
        };
        Ok(hidden.rows_affected() == 1)
    }

    async fn unhide(&self, post: PostNumber) -> Result<bool, RepositoryError> {
        let shown = match post.kind {
            PostKind::Problem => sqlx::query!(
                "UPDATE problems SET hidden_at = NULL, hidden_reason = NULL, hidden_note = NULL
                 WHERE number = $1 AND hidden_at IS NOT NULL",
                post.number,
            )
            .execute(self.pool)
            .await
            .map_err(failed("show the Problem again"))?,
            PostKind::Solution => sqlx::query!(
                "UPDATE solutions SET hidden_at = NULL, hidden_reason = NULL, hidden_note = NULL
                 WHERE number = $1 AND hidden_at IS NOT NULL",
                post.number,
            )
            .execute(self.pool)
            .await
            .map_err(failed("show the Solution again"))?,
        };
        Ok(shown.rows_affected() == 1)
    }

    async fn forget_posters_before(
        &self,
        kind: PostKind,
        posted_before: OffsetDateTime,
    ) -> Result<(), RepositoryError> {
        sqlx::query!(
            "UPDATE removed_posts SET posted_by = NULL
             WHERE kind = $1 AND posted_by IS NOT NULL AND posted_at < $2",
            kind.name(),
            posted_before,
        )
        .execute(self.pool)
        .await
        .map_err(failed(match kind {
            PostKind::Problem => "forget the posters of Removed Problems",
            PostKind::Solution => "forget the posters of Removed Solutions",
        }))?;
        Ok(())
    }
}
