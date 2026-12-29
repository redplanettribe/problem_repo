//! Where the browser is sent after a **Member** sent the form that adds an **Image** to a
//! **Problem** or to a **Solution**, or the one that deletes it (spec #281, "The API"; spec
//! #333, "Images, in the second pull request").
//!
//! The form is a plain HTML one, so every answer is a `303` to a page of the site. A refusal
//! sent back to the form names why with a code of [`ImagePageError`] in the query string, and the
//! page picks the Spanish copy for it; a post that already holds three **Images** has no code, since
//! the form's read says so. Pages are named by the post's current address, number and slug as
//! stored, since a page's own redirect from a bare number drops the query string. Nothing the
//! **Member** typed or sent travels in a URL.
//!
//! The two kinds are answered alike. Only the words of the addresses differ, as the site's copy
//! does: a **Problem's** say `foto` where a **Solution's** say `imagen`.

use axum::response::Response;
use domain::images::ImageError;
use domain::images::application::CleaningRefusal;
use domain::problems::{CapReached, PostKind, PostNumber};

use super::outcome_codes::ImagePageError;
use crate::http::redirect::{see_other, see_other_with_code, with_code, with_parameter};
use crate::http::wait::wait_in_query;
use crate::problems::{
    HiddenPostCode, ProblemEditPageError, ProblemFormCode, ProblemNoticeCode, ProblemPageError,
    ProblemPageNotice, post_path, problem_number_path,
};
use crate::solutions::{
    SolutionEditPageError, SolutionFormCode, SolutionNoticeCode, SolutionPageError,
    SolutionPageNotice, solution_number_path,
};

/// The page of the post an **Image** hangs from, at its address as stored.
pub struct PostPage {
    kind: PostKind,
    /// The path of its page, number and slug.
    path: String,
}

impl PostPage {
    /// The page of `post`, whose title, or name for a **Solution**, is `title` as stored.
    pub fn new(post: PostNumber, title: &str) -> Self {
        Self {
            kind: post.kind,
            path: post_path(post, title),
        }
    }

    /// `<page>/foto`, or `<page>/imagen`: the form that adds an **Image** to the post.
    fn form(&self) -> String {
        let word = match self.kind {
            PostKind::Problem => "foto",
            PostKind::Solution => "imagen",
        };
        format!("{}/{word}", self.path)
    }
}

/// The post's page, which says the **Image** was added.
pub fn added(page: &PostPage) -> Response {
    match page.kind {
        PostKind::Problem => see_other_with_code(
            &page.path,
            ProblemPageNotice::Post(ProblemNoticeCode::ImageAdded),
        ),
        PostKind::Solution => see_other_with_code(
            &page.path,
            SolutionPageNotice::Post(SolutionNoticeCode::ImageAdded),
        ),
    }
}

/// The post's page, which says the **Image** was deleted.
pub fn deleted(page: &PostPage) -> Response {
    match page.kind {
        PostKind::Problem => see_other_with_code(
            &page.path,
            ProblemPageNotice::Post(ProblemNoticeCode::ImageDeleted),
        ),
        PostKind::Solution => see_other_with_code(
            &page.path,
            SolutionPageNotice::Post(SolutionNoticeCode::ImageDeleted),
        ),
    }
}

/// As the edit route answers a **Blocked** **Member**: the edit page, which says they are
/// **Blocked** and whom to write to.
pub fn blocked(page: &PostPage) -> Response {
    let edit_page = format!("{}/editar", page.path);
    match page.kind {
        PostKind::Problem => see_other_with_code(
            &edit_page,
            ProblemEditPageError::Form(ProblemFormCode::Blocked),
        ),
        PostKind::Solution => see_other_with_code(
            &edit_page,
            SolutionEditPageError::Form(SolutionFormCode::Blocked),
        ),
    }
}

/// As the edit route answers a **Hidden** post: its page, which says a **Hidden** one cannot be
/// changed.
pub fn hidden(page: &PostPage) -> Response {
    match page.kind {
        PostKind::Problem => see_other_with_code(
            &page.path,
            ProblemPageError::Edit(HiddenPostCode::NotEditable),
        ),
        PostKind::Solution => see_other_with_code(
            &page.path,
            SolutionPageError::Edit(HiddenPostCode::NotEditable),
        ),
    }
}

/// As the edit route answers a number no post this **Member** posted has: `/problemas/<number>`
/// or `/soluciones/<number>`, which shows the post if anyone may see it and renders the `404`
/// page otherwise.
pub fn no_post(post: PostNumber) -> Response {
    see_other(match post.kind {
        PostKind::Problem => problem_number_path(post.number),
        PostKind::Solution => solution_number_path(post.number),
    })
}

/// The form, which shows the sentence its read gives: the post already holds three **Images**.
pub fn full(page: &PostPage) -> Response {
    see_other(page.form())
}

/// The form, naming the cap that refused the upload, though its sentence is the one the form's read
/// gives. The **Member's** caps carry the wait until one more fits, as posting's do:
/// `minutos=<n>` under an hour and `horas=<n>` otherwise, rounded up.
pub fn cap_reached(page: &PostPage, reached: CapReached) -> Response {
    let wait = match reached {
        CapReached::SiteWide(_) => None,
        CapReached::FirstDay(_) | CapReached::PerDay(_) | CapReached::PerMinute(_) => {
            Some(wait_in_query(reached.wait()))
        }
    };
    let address = with_code(&page.form(), ImagePageError::Cap(reached.into()));
    see_other(with_parameter(address, wait))
}

/// The form, naming why the file was not kept.
pub fn refused(page: &PostPage, refusal: CleaningRefusal) -> Response {
    see_other_with_code(&page.form(), ImagePageError::Picture(refusal.into()))
}

/// The form, naming the rule the description breaks.
pub fn description_refused(page: &PostPage, error: ImageError) -> Response {
    see_other_with_code(&page.form(), ImagePageError::Description(error.into()))
}
