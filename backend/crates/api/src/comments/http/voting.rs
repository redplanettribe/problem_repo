//! What pressing the pill of a **Comment** does, to cast a **Vote** or to withdraw one: the use case, the
//! log line of a refusal, and where the browser goes next (spec #516, "After pressing the pill"). The
//! checks are those of the pill of a **Post**; only where each answer leads is a **Comment's** own.

use axum::response::Response;
use domain::comments::ThreadOrder;
use domain::comments::application::{self, SentTo};
use domain::members::{Member, MemberId};
use domain::problems::application::{VoteError, VoteRequest};
use sqlx::PgPool;
use time::OffsetDateTime;

use super::requests::CommentVoteForm;
use super::seen_comment::comment_seen_by;
use super::vote_outcome;
use super::writing::{log_in_first, page_that_holds};
use super::writing_outcome::ThreadPageAddress;
use crate::app::AppState;
use crate::comments::infrastructure::PgCommentVoteRepository;
use crate::http::error::AppError;
use crate::http::site_pages;
use crate::members::{CONSENT_VERSION, PgMemberRepository};
use crate::problems::VoteAction;

/// Hands the `action` of `member` on the **Comment** numbered `number` to its use case, and answers
/// where the browser goes next, in the order of the thread that `form` carries.
///
/// Neither the **Vote** nor its withdrawal is logged with the **Member's** id: a log line that names who
/// voted for which **Comment** would be a list of voters kept where leaving the site cannot erase it.
///
/// # Errors
///
/// The database's error; every refusal is an answer.
pub async fn vote(
    state: &AppState,
    action: VoteAction,
    member: &Member,
    number: i64,
    form: &CommentVoteForm,
) -> Result<Response, AppError> {
    let request = VoteRequest {
        member,
        consent_version: CONSENT_VERSION,
        number,
    };
    let members = PgMemberRepository::new(&state.pool, &state.block_list_key);
    let votes = PgCommentVoteRepository::new(&state.pool);
    let now = OffsetDateTime::now_utc();
    let voted = match action {
        VoteAction::Cast => application::cast_vote(&members, &votes, request, now).await,
        VoteAction::Withdraw => application::withdraw_vote(&members, &votes, request, now).await,
    };
    let blocked = match voted {
        Ok(()) => false,
        Err(VoteError::Blocked) => {
            // Their id alone: with the number it would say which Comment they tried to vote for. So it
            // has no parent: the request's span would add its path, which holds the number, and the
            // id of the request, which its other lines have beside that path.
            tracing::info!(
                parent: None,
                member_id = %member.id(),
                "a Blocked Member's Vote was refused"
            );
            true
        }
        Err(VoteError::ConsentNotCurrent) => return Ok(site_pages::accept_privacy_notice_first()),
        Err(VoteError::NotFound) => return Ok(vote_outcome::no_comment(number)),
        Err(VoteError::NoMember) => {
            return log_in_first(&state.pool, SentTo::Comment(number)).await;
        }
        Err(VoteError::Repository(error)) => return Err(error.into()),
    };
    let Some(page) = page_voted_on(&state.pool, member.id(), number, form.order()).await? else {
        return Ok(vote_outcome::no_comment(number));
    };
    Ok(if blocked {
        vote_outcome::blocked(&page)
    } else {
        vote_outcome::voted(&page, number)
    })
}

/// The page of the thread, in `order`, that holds the **Comment** numbered `number` for `reader`; or
/// `None` when it is not one anyone can read. So it is looked for as nobody logged in sees it: its own
/// **Member** still sees a **Hidden** one, and the poster of a **Hidden** **Post** those under it, and the
/// block is judged before the **Comment**, so nothing else refused either yet.
async fn page_voted_on(
    pool: &PgPool,
    reader: MemberId,
    number: i64,
    order: ThreadOrder,
) -> Result<Option<ThreadPageAddress>, AppError> {
    let Some(seen) = comment_seen_by(pool, number, None).await? else {
        return Ok(None);
    };
    Ok(Some(page_that_holds(pool, reader, seen, order).await?))
}
