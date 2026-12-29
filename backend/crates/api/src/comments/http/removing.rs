//! What pressing "Sí, eliminar" on a **Comment** does: the use case, the log line it leaves, and where
//! the browser goes next.

use axum::response::Response;
use domain::comments::application::{self, CommentRemoved, RemoveCommentError, SentTo};
use domain::members::MemberId;
use domain::problems::Remover;
use sqlx::PgPool;
use time::OffsetDateTime;

use super::removal_outcome;
use super::requests::CommentRemovalForm;
use super::writing::{log_in_first, thread_page_seen_by};
use crate::comments::infrastructure::PgCommentRepository;
use crate::http::error::AppError;

/// Removes the **Comment** numbered `number` for `member_id`, and answers where the browser goes next:
/// the thread that `form` names.
///
/// # Errors
///
/// The database's error; every refusal is an answer.
pub async fn remove(
    pool: &PgPool,
    member_id: MemberId,
    number: i64,
    form: &CommentRemovalForm,
) -> Result<Response, AppError> {
    let removal = application::remove_comment(
        &PgCommentRepository::new(pool),
        number,
        Remover::Poster(member_id),
        OffsetDateTime::now_utc(),
    )
    .await;
    match removal {
        Ok(CommentRemoved::Removed(removed)) => {
            // The number and the counts, never the text: the log is not a copy of what was erased.
            tracing::info!(
                %member_id,
                number,
                reports = removed.reports,
                leaves_placeholder = removed.leaves_placeholder,
                "a Member removed a Comment"
            );
        }
        Ok(CommentRemoved::AlreadyRemoved) => {}
        Err(RemoveCommentError::NoComment) => return Ok(removal_outcome::no_comment(number)),
        Err(RemoveCommentError::NoMember) => {
            return log_in_first(pool, SentTo::Comment(number)).await;
        }
        Err(RemoveCommentError::Repository(error)) => return Err(error.into()),
    }
    let page = match form.post() {
        Some(post) => thread_page_seen_by(pool, member_id, post, form.page()).await?,
        None => None,
    };
    Ok(
        page.map_or_else(removal_outcome::removed_with_no_thread, |page| {
            removal_outcome::removed_from(&page)
        }),
    )
}
