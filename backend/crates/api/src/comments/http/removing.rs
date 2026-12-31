//! What pressing "Sí, eliminar" on a **Comment** does: the use case, the log line it leaves, and where
//! the browser goes next.

use axum::response::Response;
use domain::comments::ThreadOrder;
use domain::comments::application::{self, CommentRemoved, RemoveCommentError, SentTo};
use domain::members::{Member, MemberId};
use domain::problems::Remover;
use sqlx::PgPool;
use time::OffsetDateTime;

use super::removal_outcome;
use super::requests::CommentRemovalForm;
use super::routes::COMMENTS_PER_PAGE;
use super::writing::{log_in_first, thread_page_seen_by};
use super::writing_outcome::ThreadPageAddress;
use crate::comments::infrastructure::{self, PgCommentRepository};
use crate::http::error::AppError;
use crate::members::CONSENT_VERSION;

/// Removes the **Comment** numbered `number` for `member`, and answers where the browser goes next: where
/// "Eliminar" was pressed, as `form` says, the thread or the **Member's** own list.
///
/// # Errors
///
/// The database's error; every refusal is an answer.
pub async fn remove(
    pool: &PgPool,
    member: &Member,
    number: i64,
    form: &CommentRemovalForm,
) -> Result<Response, AppError> {
    let member_id = member.id();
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
    if let Some(page) = thread_to_return_to(pool, member, form).await? {
        return Ok(removal_outcome::removed_from(&page));
    }
    let page = match form.post() {
        // The page beside it is one of its thread, not of the list.
        Some(_) => 1,
        None => form.page(),
    };
    let last = last_page_of_the_list(pool, member_id).await?;
    Ok(removal_outcome::removed_from_the_list(page.min(last)))
}

/// The page of the thread that `form` names, in its default order, or `None` when it names none, as on
/// the list, or when `member` may not read it: they see no such **Post**, or its page would send them
/// on to accept the **Privacy notice** in force, and tell them nothing.
async fn thread_to_return_to(
    pool: &PgPool,
    member: &Member,
    form: &CommentRemovalForm,
) -> Result<Option<ThreadPageAddress>, AppError> {
    match form.post() {
        Some(post) if member.consent_is_current(CONSENT_VERSION) => {
            // The confirmation page is reached by a link that carries no order.
            let order = ThreadOrder::default();
            thread_page_seen_by(pool, member.id(), post, form.page(), order).await
        }
        _ => Ok(None),
    }
}

async fn last_page_of_the_list(pool: &PgPool, member: MemberId) -> Result<i64, sqlx::Error> {
    let total = infrastructure::count_posted_by_member(pool, member).await?;
    Ok(infrastructure::pages_of(total, COMMENTS_PER_PAGE.into()))
}
