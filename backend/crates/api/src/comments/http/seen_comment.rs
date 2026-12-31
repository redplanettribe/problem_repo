//! One **Comment** found by its number as a reader sees it, with the **Post** it is under: for its
//! own read, for a **Report** about it, and for the way back to the thread after
//! writing or voting.

use domain::comments::ThreadOrder;
use domain::members::MemberId;
use domain::problems::{PostId, PostKind, PostNumber};
use sqlx::PgPool;

use super::routes::COMMENTS_PER_PAGE;
use crate::comments::infrastructure::{self, SingleCommentReadModel};
use crate::problems;
use crate::solutions;

/// A **Comment** a reader sees, a **Reply** or not, whose **Post** they see too.
pub struct SeenComment {
    pub comment: SingleCommentReadModel,
    pub post: PostId,
    /// The title of its **Problem** or the name of its **Solution**.
    pub post_title: String,
}

impl SeenComment {
    /// The page of its **Post's** thread, read in `order`, that holds it for `reader`; a **Reply's** is
    /// that of the **Comment** it hangs under. It can change, so it is worked out each time (ADR 0029).
    ///
    /// # Errors
    ///
    /// The database's error.
    pub async fn page_for(
        &self,
        pool: &PgPool,
        reader: Option<MemberId>,
        order: ThreadOrder,
    ) -> Result<i64, sqlx::Error> {
        let holds_it = self.comment.directly_under_the_post;
        let before = infrastructure::count_before(pool, self.post, holds_it, reader, order).await?;
        Ok(before / i64::from(COMMENTS_PER_PAGE) + 1)
    }
}

/// The **Comment** numbered `number`, or `None` when `reader` sees none with it, or not its **Post**.
///
/// # Errors
///
/// The database's error.
pub async fn comment_seen_by(
    pool: &PgPool,
    number: i64,
    reader: Option<MemberId>,
) -> Result<Option<SeenComment>, sqlx::Error> {
    let Some(comment) = infrastructure::single_comment(pool, number, reader).await? else {
        return Ok(None);
    };
    let post = post_seen_by(pool, comment.post, reader).await?;
    Ok(post.map(|(post, post_title)| SeenComment {
        comment,
        post,
        post_title,
    }))
}

/// The id of `post` and its title, or its name when it is a **Solution**, or `None` when `reader`
/// sees no such **Post**.
///
/// # Errors
///
/// The database's error.
pub async fn post_seen_by(
    pool: &PgPool,
    post: PostNumber,
    reader: Option<MemberId>,
) -> Result<Option<(PostId, String)>, sqlx::Error> {
    Ok(match post.kind {
        PostKind::Problem => problems::by_number(pool, post.number, reader)
            .await?
            .map(|problem| (PostId::problem(problem.id), problem.title)),
        PostKind::Solution => solutions::by_number(pool, post.number, reader)
            .await?
            .map(|solution| (PostId::solution(solution.id), solution.name)),
    })
}
