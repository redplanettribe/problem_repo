//! Where the browser is sent after a **Member** sent the form that writes a **Comment** or a **Reply**
//! (spec #480, "Writing"), and after an edit was saved, which leads to the **Comment** too.
//!
//! The forms are plain HTML ones in the thread of a **Post**, so every answer is a `303` to a page of
//! the site: written, the page of the thread that holds the **Comment**, at it; refused, the page
//! with the form it was sent from, at that form, with a code of [`CommentCode`], what travels beside
//! it and the text typed (ADR 0019). The page is named by its current address, since the redirect
//! from a bare number drops the query string.

use axum::response::Response;
use domain::comments::ThreadOrder;
use domain::comments::application::EarlierComment;
use domain::members::{DestinationNumber, LoginDestination};
use domain::problems::{CapReached, PostKind, PostNumber};

use super::address::{
    COMMENT_FORM, comment_fragment, comment_number_path, comment_path, ordered_thread_page_path,
    reply_form_fragment,
};
use super::outcome_codes::{CommentCode, CommentNoticeCode};
use crate::http::redirect::{see_other, with_code, with_parameter};
use crate::http::site_pages;
use crate::http::typed_in_query::with_typed;
use crate::http::wait::wait_in_query;
use crate::problems::{ProblemPageError, ProblemPageNotice, post_number_path, post_path};
use crate::solutions::{SolutionPageError, SolutionPageNotice};

/// Where one page of the thread of a **Post** is, a **Post** the **Member** sees.
pub struct ThreadPageAddress {
    pub post: PostNumber,
    /// The title of the **Problem** or the name of the **Solution**, which its slug is made from.
    pub post_title: String,
    /// The order `page` is one of.
    pub order: ThreadOrder,
    pub page: i64,
}

impl ThreadPageAddress {
    /// The page, with no fragment.
    pub fn path(&self) -> String {
        let post_page = post_path(self.post, &self.post_title);
        ordered_thread_page_path(&post_page, self.order, self.page)
    }

    /// The page, told why something sent from its thread was refused.
    pub fn refusing(&self, code: CommentCode) -> String {
        let path = self.path();
        match self.post.kind {
            PostKind::Problem => with_code(&path, ProblemPageError::Comment(code)),
            PostKind::Solution => with_code(&path, SolutionPageError::Comment(code)),
        }
    }

    /// The page, which says `notice` at the head of the thread.
    pub fn saying(&self, notice: CommentNoticeCode) -> String {
        let path = self.path();
        match self.post.kind {
            PostKind::Problem => with_code(&path, ProblemPageNotice::Comment(notice)),
            PostKind::Solution => with_code(&path, SolutionPageNotice::Comment(notice)),
        }
    }
}

/// Which form of a thread the **Member** is sent back to.
#[derive(Debug, Clone, Copy)]
pub enum ThreadForm {
    /// The one at the end, which writes a **Comment** directly under the **Post**.
    AtTheEnd,
    /// The one under the **Comment** with this number, which may be a **Reply** itself.
    Under(i64),
}

/// Why nothing was written: the code, and what travels beside it.
pub struct Refusal {
    code: CommentCode,
    parameter: Option<String>,
}

impl Refusal {
    /// The **Comment** answered cannot be, so its form is not one to go back to.
    pub const fn is_about_the_comment_answered(&self) -> bool {
        matches!(self.code, CommentCode::AnsweredUnavailable)
    }
}

impl From<CommentCode> for Refusal {
    fn from(code: CommentCode) -> Self {
        Self {
            code,
            parameter: None,
        }
    }
}

impl From<EarlierComment> for Refusal {
    fn from(earlier: EarlierComment) -> Self {
        Self {
            code: CommentCode::AlreadyWritten,
            parameter: Some(format!("comentario={}", earlier.comment.number)),
        }
    }
}

impl From<CapReached> for Refusal {
    fn from(reached: CapReached) -> Self {
        Self {
            code: reached.into(),
            parameter: Some(wait_in_query(reached.wait())),
        }
    }
}

/// To the **Comment** numbered `number`, on `page`, which says what was done to it.
pub fn at_the_comment(
    page: &ThreadPageAddress,
    number: i64,
    notice: CommentNoticeCode,
) -> Response {
    see_other(format!(
        "{}{}",
        page.saying(notice),
        comment_fragment(number)
    ))
}

/// To the address of the **Comment** numbered `number` under `post`, which the **Member** no longer
/// sees: it went as soon as it was written, so that renders the `404` page.
pub fn written_and_gone(post: PostNumber, number: i64) -> Response {
    see_other(comment_path(&post_number_path(post), number))
}

/// Back to `form` on `page`, naming why nothing was written, with the `text` typed.
pub fn refused(
    page: &ThreadPageAddress,
    form: ThreadForm,
    refusal: Refusal,
    text: &str,
) -> Response {
    let address = page.refusing(refusal.code);
    let (answered, fragment) = match form {
        ThreadForm::AtTheEnd => (None, COMMENT_FORM.to_owned()),
        ThreadForm::Under(number) => (
            Some(format!("responder={number}")),
            reply_form_fragment(number),
        ),
    };
    let address = with_parameter(with_parameter(address, answered), refusal.parameter);
    let address = with_typed(&address, [("text", text)], []);
    see_other(format!("{address}{fragment}"))
}

/// To the page of `post`, which renders the `404` page: the **Member** sees none with the number.
pub fn no_post(post: PostNumber) -> Response {
    see_other(post_number_path(post))
}

/// To the `404` page, for a **Reply** to the number of no **Comment** the **Member** sees, whose form
/// named no **Post** to go back to.
pub fn no_comment(number: i64) -> Response {
    see_other(comment_number_path(number))
}

/// To the login page, which then leads back to the form at the end of the thread of `post`: nobody is
/// logged in.
pub fn log_in_to_comment(post: PostNumber) -> Response {
    let form = DestinationNumber::new(post.number)
        .map(|number| LoginDestination::CommentForm(post.kind, number));
    site_pages::log_in_first(form)
}

/// To the login page, which then leads back to the **Comment** numbered `comment` under `post`, or to
/// the home page when anyone sees no such one, `post` being `None`: nobody is logged in.
pub fn log_in_to_answer(post: Option<PostNumber>, comment: i64) -> Response {
    let destination = post.and_then(|post| {
        Some(LoginDestination::Comment {
            kind: post.kind,
            post: DestinationNumber::new(post.number)?,
            comment: DestinationNumber::new(comment)?,
        })
    });
    site_pages::log_in_first(destination)
}
