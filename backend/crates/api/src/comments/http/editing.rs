//! What saving the edit form of a **Comment** does: the use case, the log line each answer leaves, and
//! where the browser goes next.

use axum::response::Response;
use domain::comments::ThreadOrder;
use domain::comments::application::{
    self, CommentEdited, EditCommentError, EditCommentRequest, SentTo,
};
use domain::members::{Member, MemberId};
use sqlx::PgPool;
use time::OffsetDateTime;

use super::edit_outcome;
use super::outcome_codes::{CommentEditPageError, CommentNoticeCode};
use super::requests::CommentEditForm;
use super::seen_comment::comment_seen_by;
use super::writing::{log_in_first, page_that_holds};
use super::writing_outcome;
use crate::app::AppState;
use crate::comments::infrastructure::PgCommentRepository;
use crate::http::error::AppError;
use crate::http::site_pages;
use crate::members::{CONSENT_VERSION, PgMemberRepository};

/// Hands what `member` sent for the **Comment** numbered `number` to the use case, and answers where
/// the browser goes next.
///
/// # Errors
///
/// The database's error; every refusal is an answer.
pub async fn edit(
    state: &AppState,
    member: &Member,
    number: i64,
    form: &CommentEditForm,
) -> Result<Response, AppError> {
    let request = EditCommentRequest {
        member,
        consent_version: CONSENT_VERSION,
        number,
        text: &form.text,
    };
    let edited = application::edit_comment(
        &PgMemberRepository::new(&state.pool, &state.block_list_key),
        &PgCommentRepository::new(&state.pool),
        request,
        OffsetDateTime::now_utc(),
    )
    .await;
    let member_id = member.id();
    let error = match edited {
        Ok(edited) => {
            // One that changed nothing left nothing to log.
            if edited == CommentEdited::Saved {
                tracing::info!(%member_id, number, "a Member edited a Comment");
            }
            return to_the_comment(&state.pool, member_id, number).await;
        }
        Err(EditCommentError::ConsentNotCurrent) => {
            return Ok(site_pages::accept_privacy_notice_first());
        }
        Err(EditCommentError::NoComment) => return Ok(edit_outcome::no_comment(number)),
        Err(EditCommentError::NoMember) => {
            return log_in_first(&state.pool, SentTo::Comment(number)).await;
        }
        Err(EditCommentError::Repository(error)) => return Err(error.into()),
        Err(EditCommentError::Blocked) => {
            tracing::info!(%member_id, "a Blocked Member's edit of a Comment was refused");
            CommentEditPageError::Blocked
        }
        Err(EditCommentError::HiddenPost) => CommentEditPageError::HiddenPost,
        Err(EditCommentError::Hidden) => CommentEditPageError::Hidden,
        Err(EditCommentError::Text(error)) => error.into(),
    };
    back_to_the_edit_page(&state.pool, member_id, number, error, &form.text).await
}

/// To the **Comment** numbered `number`, on the page of the thread that holds it for `reader`, which
/// says that it was edited. It is in the default order: the edit page is reached by a link that
/// carries none.
async fn to_the_comment(
    pool: &PgPool,
    reader: MemberId,
    number: i64,
) -> Result<Response, AppError> {
    let Some(seen) = comment_seen_by(pool, number, Some(reader)).await? else {
        // Removed since it was saved.
        return Ok(edit_outcome::no_comment(number));
    };
    let page = page_that_holds(pool, reader, seen, ThreadOrder::default()).await?;
    let notice = CommentNoticeCode::Edited;
    Ok(writing_outcome::at_the_comment(&page, number, notice))
}

/// The edit page of the **Comment** numbered `number`, told `error`, with the `text` typed; or the
/// `404` page when `reader` sees no such one, as under a **Hidden** **Post** somebody else posted.
async fn back_to_the_edit_page(
    pool: &PgPool,
    reader: MemberId,
    number: i64,
    error: CommentEditPageError,
    text: &str,
) -> Result<Response, AppError> {
    let seen = comment_seen_by(pool, number, Some(reader)).await?;
    Ok(seen.map_or_else(
        || edit_outcome::no_comment(number),
        |seen| edit_outcome::refused(seen.comment.post, &seen.post_title, number, error, text),
    ))
}
