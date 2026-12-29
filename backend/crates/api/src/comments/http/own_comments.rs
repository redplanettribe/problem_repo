//! A **Member's** own **Comments**, as their private list and the page that confirms removing one from
//! it read them: each with what they still see of the **Post** it is under.

use std::collections::HashMap;

use domain::members::MemberId;
use domain::problems::PostKind;
use sqlx::PgPool;
use uuid::Uuid;

use super::responses::OwnCommentResponse;
use crate::comments::infrastructure::{self, OwnCommentReadModel};
use crate::http::pagination::{Page, PageRequest};
use crate::problems::{self, PostTitleReadModel};
use crate::solutions;

/// The page `request` asks for of the **Comments** that `member` wrote, newest first.
///
/// # Errors
///
/// The database's error.
pub async fn page_of(
    pool: &PgPool,
    member: MemberId,
    request: PageRequest,
) -> Result<Page<OwnCommentResponse>, sqlx::Error> {
    let (limit, offset) = (request.limit(), request.offset());
    let comments = infrastructure::posted_by_member(pool, member, limit, offset).await?;
    let total = infrastructure::count_posted_by_member(pool, member).await?;
    let items = with_their_posts(pool, member, comments).await?;
    Ok(Page::new(request, items, total))
}

/// The **Comment** numbered `number`, or `None` when `member` posted none with it.
///
/// # Errors
///
/// The database's error.
pub async fn numbered(
    pool: &PgPool,
    member: MemberId,
    number: i64,
) -> Result<Option<OwnCommentResponse>, sqlx::Error> {
    let comment = infrastructure::own_comment(pool, member, number).await?;
    Ok(with_their_posts(pool, member, comment).await?.pop())
}

/// `comments`, in their order, each with its **Post** when `member` sees that: the feature that owns the
/// **Post** says so, once for all those of its kind.
async fn with_their_posts(
    pool: &PgPool,
    member: MemberId,
    comments: impl IntoIterator<Item = OwnCommentReadModel>,
) -> Result<Vec<OwnCommentResponse>, sqlx::Error> {
    let comments: Vec<_> = comments.into_iter().collect();
    let ids_of = |kind: PostKind| -> Vec<Uuid> {
        let posts = comments.iter().map(|comment| comment.post);
        posts
            .filter(|post| post.kind == kind)
            .map(|post| post.id)
            .collect()
    };
    let reader = Some(member);
    let problems = problems::titles_of(pool, &ids_of(PostKind::Problem), reader).await?;
    let solutions = solutions::titles_of(pool, &ids_of(PostKind::Solution), reader).await?;
    let [problems, solutions] = [problems, solutions].map(by_id);
    Ok(comments
        .into_iter()
        .map(|comment| {
            let seen = match comment.post.kind {
                PostKind::Problem => &problems,
                PostKind::Solution => &solutions,
            };
            let post = seen.get(&comment.post.id);
            OwnCommentResponse::new(&comment, post)
        })
        .collect())
}

fn by_id(posts: Vec<PostTitleReadModel>) -> HashMap<Uuid, PostTitleReadModel> {
    posts.into_iter().map(|post| (post.id, post)).collect()
}
