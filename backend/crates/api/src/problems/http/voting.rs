//! What the routes that cast and withdraw a **Vote** share (ADR 0027). The two actions are for
//! those on a **Comment** too; `PillPressed`, the pill of a post and what each answer of a use
//! case becomes, is for those on a **Problem** and on a **Solution** alone. Which use case runs,
//! over which rows, is each feature's own.

use axum::response::Response;
use domain::members::Member;
use domain::problems::PostNumber;
use domain::problems::application::{VoteError, VoteRequest};

use super::requests::VoteForm;
use super::vote_outcome::{self, VotedFrom, VotedOn};
use crate::http::error::AppError;
use crate::http::site_pages;
use crate::members::CONSENT_VERSION;

/// Which of the pill's two forms was posted. Two actions, not a toggle, so a request sent
/// twice never flips a **Vote** the **Member** did not mean to flip.
#[derive(Debug, Clone, Copy)]
pub enum VoteAction {
    Cast,
    Withdraw,
}

/// The pill of a post, pressed by a **Member** who is logged in.
pub struct PillPressed {
    member: Member,
    post: PostNumber,
    from: VotedFrom,
}

impl PillPressed {
    /// The pill of `post`, pressed by `member` where `form` says.
    pub fn new(member: Member, post: PostNumber, form: &VoteForm) -> Self {
        Self {
            member,
            post,
            from: VotedFrom::from_form(form),
        }
    }

    /// What the use case of either action is asked.
    pub const fn request(&self) -> VoteRequest<'_> {
        VoteRequest {
            member: &self.member,
            consent_version: CONSENT_VERSION,
            number: self.post.number,
        }
    }

    /// Where the browser goes next, when the use case answered `voted`: the post's title, or
    /// name for a **Solution**, as stored, or why nothing changed. `visible_title` reads it as
    /// anyone sees the post, and runs only for a **Blocked** **Member**, whose refusal comes
    /// before the post is looked for.
    ///
    /// Neither the **Vote** nor its withdrawal is logged with the **Member's** id: only the count
    /// is public, and a log line naming who voted for which post would be a list of voters
    /// kept where leaving the site cannot erase it (spec #237). A **Blocked** Member's refusal is
    /// logged with their id, as for posting.
    pub async fn answer(
        &self,
        voted: Result<String, VoteError>,
        visible_title: impl Future<Output = Result<Option<String>, sqlx::Error>>,
    ) -> Result<Response, AppError> {
        let post = self.post;
        match voted {
            Ok(title) => {
                let on = VotedOn {
                    post,
                    title: Some(&title),
                };
                Ok(vote_outcome::voted(&self.from, &on))
            }
            Err(VoteError::ConsentNotCurrent) => Ok(site_pages::accept_privacy_notice_first()),
            Err(VoteError::Blocked) => {
                // Their id alone, as for posting: with the number it would say which post they
                // tried to vote for.
                tracing::info!(member_id = %self.member.id(), "a Blocked Member's Vote was refused");
                self.blocked(visible_title).await
            }
            Err(VoteError::NotFound) => Ok(vote_outcome::no_post(post)),
            Err(VoteError::NoMember) => Ok(site_pages::log_in_to_return_to(post)),
            Err(VoteError::Repository(error)) => Err(error.into()),
        }
    }

    /// Back where a **Blocked** **Member** pressed the pill. Only the address of the post's own
    /// page needs its title; with no such post, it is the bare number, which renders the `404`
    /// page.
    async fn blocked(
        &self,
        visible_title: impl Future<Output = Result<Option<String>, sqlx::Error>>,
    ) -> Result<Response, AppError> {
        let post = self.post;
        if self.from != VotedFrom::PostPage {
            let on = VotedOn { post, title: None };
            return Ok(vote_outcome::blocked(&self.from, &on));
        }
        let Some(title) = visible_title.await? else {
            return Ok(vote_outcome::no_post(post));
        };
        let on = VotedOn {
            post,
            title: Some(&title),
        };
        Ok(vote_outcome::blocked(&self.from, &on))
    }
}
