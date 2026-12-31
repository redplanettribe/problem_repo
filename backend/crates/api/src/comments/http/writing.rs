//! What the routes that write a **Comment** share, under a **Problem**, under a **Solution** and in
//! answer to another: the one use case, the log line each answer leaves, and which page of the thread
//! the browser goes to next. An edit and a **Vote** take from here where nobody logged in goes and
//! that page, and a removal where nobody logged in goes and the page of a thread it leads back to.

use axum::response::Response;
use domain::comments::ThreadOrder;
use domain::comments::application::{
    self, CommentWritten, NotWritten, SentTo, WriteCommentError, WriteCommentRequest,
    WrittenComment,
};
use domain::members::{Member, MemberId};
use domain::problems::PostNumber;
use sqlx::PgPool;
use time::OffsetDateTime;
use uuid::Uuid;

use super::outcome_codes::{CommentCode, CommentNoticeCode};
use super::requests::{CommentForm, ReplyForm};
use super::routes::COMMENTS_PER_PAGE;
use super::seen_comment::{SeenComment, comment_seen_by, post_seen_by};
use super::writing_outcome::{self, Refusal, ThreadForm, ThreadPageAddress};
use crate::app::AppState;
use crate::comments::infrastructure::{self, PgCommentRepository};
use crate::http::error::AppError;
use crate::http::site_pages;
use crate::members::{CONSENT_VERSION, PgMemberRepository};

/// A form of a thread, as a **Member** sent it.
pub struct SentForm<'a> {
    sent_to: SentTo,
    text: &'a str,
    /// The **Post** whose thread it stands in; `None` when a form that answers a **Comment** names
    /// none.
    post: Option<PostNumber>,
    /// The page of that thread it stands on, in `order`, as it says.
    page: i64,
    /// The order that thread was being read in, as is every page of it an answer leads to.
    order: ThreadOrder,
}

impl<'a> SentForm<'a> {
    /// `form`, at the end of the thread of `post`.
    pub fn at_the_end(post: PostNumber, form: &'a CommentForm) -> Self {
        Self {
            sent_to: SentTo::Post(post),
            text: &form.text,
            post: Some(post),
            page: form.page(),
            order: form.order(),
        }
    }

    /// `form`, under the **Comment** numbered `number`.
    pub fn under(number: i64, form: &'a ReplyForm) -> Self {
        Self {
            sent_to: SentTo::Comment(number),
            text: &form.text,
            post: form.post(),
            page: form.page(),
            order: form.order(),
        }
    }
}

/// Hands what `member` sent to the use case, and answers where the browser goes next.
///
/// # Errors
///
/// The database's error; every refusal is an answer.
pub async fn write(
    state: &AppState,
    member: &Member,
    form: &SentForm<'_>,
) -> Result<Response, AppError> {
    let request = WriteCommentRequest {
        member,
        consent_version: CONSENT_VERSION,
        id: Uuid::now_v7(),
        sent_to: form.sent_to,
        text: form.text,
    };
    let written = application::write_comment(
        &PgMemberRepository::new(&state.pool, &state.block_list_key),
        &PgCommentRepository::new(&state.pool),
        &state.email_sender,
        request,
        OffsetDateTime::now_utc(),
    )
    .await;
    let reader = member.id();
    let refusal = match written {
        Ok(written) => {
            log_written(reader, &written);
            return to_the_comment(&state.pool, reader, written.comment(), form.order).await;
        }
        Err(WriteCommentError::ConsentNotCurrent) => {
            return Ok(site_pages::accept_privacy_notice_first());
        }
        Err(WriteCommentError::Repository(error)) => return Err(error.into()),
        Err(WriteCommentError::Blocked) => {
            tracing::info!(member_id = %reader, "a Blocked Member's Comment was refused");
            CommentCode::Blocked.into()
        }
        Err(WriteCommentError::Text(error)) => CommentCode::from(error).into(),
        Err(WriteCommentError::NotWritten(refused)) => match refusal_of(reader, refused) {
            Some(refusal) => refusal,
            None => return log_in_first(&state.pool, form.sent_to).await,
        },
    };
    back_to_the_form(&state.pool, reader, form, refusal).await
}

/// To the login page, which then leads back to where `sent_to` is written to: nobody is logged in.
///
/// # Errors
///
/// The database's error.
pub async fn log_in_first(pool: &PgPool, sent_to: SentTo) -> Result<Response, AppError> {
    Ok(match sent_to {
        SentTo::Post(post) => writing_outcome::log_in_to_comment(post),
        SentTo::Comment(number) => {
            let answered = comment_seen_by(pool, number, None).await?;
            writing_outcome::log_in_to_answer(answered.map(|seen| seen.comment.post), number)
        }
    })
}

/// Logs a **Comment** stored, warning when it closed commenting for everyone.
fn log_written(member_id: MemberId, written: &CommentWritten) {
    let number = written.comment().number;
    match written {
        CommentWritten::Stored(_) => {
            tracing::info!(%member_id, number, "a Member wrote a Comment");
        }
        CommentWritten::StoredFillingSiteCap(_, cap) => tracing::warn!(
            %member_id,
            number,
            limit = cap.limit(),
            window_hours = cap.window().whole_hours(),
            "a Comment filled the site-wide cap; commenting is closed until the window rolls over"
        ),
        CommentWritten::Repeat(_) => {}
    }
}

/// Why storage wrote nothing, logging a cap that is reached; or `None` when the **Member** left the
/// site while writing, so nobody is logged in any more.
fn refusal_of(member_id: MemberId, refused: NotWritten) -> Option<Refusal> {
    Some(match refused {
        NotWritten::NoMember => return None,
        // Only its poster is told: to anyone else the page this leads to is the 404 one.
        NotWritten::NoPost | NotWritten::HiddenPost => CommentCode::HiddenPost.into(),
        NotWritten::NoComment | NotWritten::HiddenComment => {
            CommentCode::AnsweredUnavailable.into()
        }
        NotWritten::AlreadyWritten(earlier) => earlier.into(),
        NotWritten::Full => CommentCode::Full.into(),
        NotWritten::CapReached(reached) => {
            tracing::info!(%member_id, ?reached, "a Comment was refused by a cap");
            reached.into()
        }
    })
}

/// To `comment`, on the page of the thread, in `order`, that holds it for `reader`, who wrote it.
async fn to_the_comment(
    pool: &PgPool,
    reader: MemberId,
    comment: WrittenComment,
    order: ThreadOrder,
) -> Result<Response, AppError> {
    let WrittenComment {
        number,
        post,
        reply,
    } = comment;
    let Some(seen) = comment_seen_by(pool, number, Some(reader)).await? else {
        return Ok(writing_outcome::written_and_gone(post, number));
    };
    let page = page_that_holds(pool, reader, seen, order).await?;
    let notice = match reply {
        None => CommentNoticeCode::Written,
        Some(_) => CommentNoticeCode::ReplyWritten,
    };
    Ok(writing_outcome::at_the_comment(&page, number, notice))
}

/// The page of the thread, in `order`, that holds `seen` for `reader`.
///
/// # Errors
///
/// The database's error.
pub async fn page_that_holds(
    pool: &PgPool,
    reader: MemberId,
    seen: SeenComment,
    order: ThreadOrder,
) -> Result<ThreadPageAddress, AppError> {
    Ok(ThreadPageAddress {
        post: seen.comment.post,
        order,
        page: seen.page_for(pool, Some(reader), order).await?,
        post_title: seen.post_title,
    })
}

/// The page `page` of the thread of `post`, in `order`, or the last one when `reader` has fewer; or
/// `None` when they see no such **Post**.
///
/// The site leads a page past the last to the last one too, but drops the query string, which holds
/// what the page has to say.
///
/// # Errors
///
/// The database's error.
pub async fn thread_page_seen_by(
    pool: &PgPool,
    reader: MemberId,
    post: PostNumber,
    page: i64,
    order: ThreadOrder,
) -> Result<Option<ThreadPageAddress>, AppError> {
    let Some((id, post_title)) = post_seen_by(pool, post, Some(reader)).await? else {
        return Ok(None);
    };
    let thread = infrastructure::count_thread(pool, id, Some(reader)).await?;
    Ok(Some(ThreadPageAddress {
        post,
        post_title,
        order,
        page: page.min(thread.pages_of(COMMENTS_PER_PAGE.into())),
    }))
}

/// Back to the form `reader` sent, told the `refusal`, in the order it was sent from: the one under a
/// **Comment** on the page that holds it now, while they still see it and may answer it; else the one
/// at the end of the thread.
async fn back_to_the_form(
    pool: &PgPool,
    reader: MemberId,
    form: &SentForm<'_>,
    refusal: Refusal,
) -> Result<Response, AppError> {
    if let SentTo::Comment(number) = form.sent_to
        && !refusal.is_about_the_comment_answered()
        && let Some(seen) = comment_seen_by(pool, number, Some(reader)).await?
        // The text is judged first, so a refusal about it says nothing of a Comment Hidden meanwhile.
        && !seen.comment.hidden_or_under_hidden
    {
        let page = page_that_holds(pool, reader, seen, form.order).await?;
        let under_it = ThreadForm::Under(number);
        return Ok(writing_outcome::refused(
            &page, under_it, refusal, form.text,
        ));
    }
    let post = match (form.post, form.sent_to) {
        (Some(post), _) | (None, SentTo::Post(post)) => post,
        (None, SentTo::Comment(number)) => return Ok(writing_outcome::no_comment(number)),
    };
    let Some(page) = thread_page_seen_by(pool, reader, post, form.page, form.order).await? else {
        return Ok(writing_outcome::no_post(post));
    };
    let at_the_end = ThreadForm::AtTheEnd;
    Ok(writing_outcome::refused(
        &page, at_the_end, refusal, form.text,
    ))
}
