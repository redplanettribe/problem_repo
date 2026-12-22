//! Where the browser is sent after a **Member** posted the form at `/publicar` (spec #202).
//!
//! The form is a plain HTML one, so every answer is a `303` to a page of the site, and a
//! refusal names why with a code of [`PostingPageError`] in the query string, for a duplicate the
//! number of the **Problem** already posted, for a cap the wait, and for a **Tag** out of shape or
//! refused that Tag. The page picks the Spanish copy for the code. Nothing else the Member typed
//! travels in a URL, so the form comes back empty.

use axum::response::Response;
use domain::members::LoginDestination;
use domain::problems::application::PostedProblem;
use domain::problems::{CapReached, CategoryError, ProblemError, TagCapReached, TagError, Wait};

use super::address::problem_path;
use super::outcome_codes::{
    CategoriesCode, PostingCapCode, PostingPageError, ProblemFormCode, ProblemPageNotice,
    ProblemTextCode, TagsCode,
};
use crate::http::redirect::{
    bare_code, percent_encoded, see_other, see_other_with_code, with_code, with_parameter,
};
use crate::http::site_pages;
use crate::http::wait::wait_in_query;

/// The form that posts a **Problem**.
const POSTING_PAGE: &str = "/publicar";

/// To the page of the **Problem** the post led to, which says it was posted: the one just
/// stored, or the one the Member posted moments before.
pub fn posted(problem: &PostedProblem) -> Response {
    let page = problem_path(problem.number, &problem.title);
    see_other_with_code(&page, ProblemPageNotice::Posted)
}

/// To the login page, which then leads back to the form: nobody is logged in.
pub fn log_in_first() -> Response {
    site_pages::log_in_first(Some(LoginDestination::PostingForm))
}

/// Back to the form, which says the **Member** is **Blocked** and whom to write to.
pub fn blocked() -> Response {
    back_to_posting_page(PostingPageError::Form(ProblemFormCode::Blocked), None)
}

/// Back to the form, naming the rule what was typed breaks.
pub fn refused(error: ProblemError) -> Response {
    back_to_posting_page(PostingPageError::Text(error.into()), None)
}

/// Back to the form, naming the rule the choice of **Categories** breaks.
pub fn categories_refused(error: CategoryError) -> Response {
    back_to_posting_page(PostingPageError::Categories(error.into()), None)
}

/// Back to the form, naming the rule the **Tags** break, and the first **Tag** out of shape or
/// refused.
pub fn tags_refused(error: &TagError) -> Response {
    back_to_posting_page(PostingPageError::Tags(error.into()), tag_in_query(error))
}

/// Back to the form, which links to the **Problem** numbered `number`: the **Member** posted
/// the same one before.
pub fn duplicate(number: i64) -> Response {
    back_to_posting_page(
        PostingPageError::Form(ProblemFormCode::Duplicate),
        Some(duplicate_in_query(number)),
    )
}

/// Back to the form, which says which cap refused the post and how long until one more fits,
/// rounded up (ADR 0019).
pub fn cap_reached(reached: CapReached) -> Response {
    back_to_posting_page(
        PostingPageError::Cap(reached.into()),
        Some(wait_in_query(reached.wait())),
    )
}

/// Back to the form, which says the **Tags** it would create pass the cap on new Tags and how
/// many hours until they fit.
pub fn tag_cap_reached(reached: TagCapReached) -> Response {
    back_to_posting_page(
        PostingPageError::Tags(TagsCode::NewTagCap),
        Some(tag_wait_in_query(reached)),
    )
}

fn back_to_posting_page(error: PostingPageError, parameter: Option<String>) -> Response {
    see_other(with_parameter(with_code(POSTING_PAGE, error), parameter))
}

/// How much of a **Tag** out of shape travels back in the URL: a Tag holds at most 30
/// characters, so this shows the person what they typed and bounds the `Location` header.
const NAMED_TAG_CHARACTERS: usize = 40;

/// The first **Tag** out of shape or refused as it travels beside its code, percent-encoded, or
/// none when `error` is about no Tag in particular.
pub fn tag_in_query(error: &TagError) -> Option<String> {
    let (TagError::OutOfShape { tag } | TagError::Unavailable { tag }) = error else {
        return None;
    };
    let named: String = tag.chars().take(NAMED_TAG_CHARACTERS).collect();
    Some(format!("etiqueta={}", percent_encoded(&named)))
}

/// The number of the **Problem** already posted, as it travels beside the code of a duplicate.
pub fn duplicate_in_query(number: i64) -> String {
    format!("numero={number}")
}

/// The hours until the new **Tags** fit, as they travel beside the code of their cap.
pub fn tag_wait_in_query(reached: TagCapReached) -> String {
    wait_in_query(Wait::Hours(reached.hours()))
}

// What the forms of a Solution, whose pages have no set yet, take as strings (spec #388).

/// The code that names the rule the text of a **Problem** breaks.
pub fn problem_refusal_code(error: ProblemError) -> String {
    bare_code(ProblemTextCode::from(error))
}

/// The code that names the rule the choice of **Categories** breaks.
pub fn category_refusal_code(error: CategoryError) -> String {
    bare_code(CategoriesCode::from(error))
}

/// The code that names the rule the **Tags** break, with the first **Tag** out of shape or
/// refused.
pub fn tag_refusal(error: &TagError) -> String {
    with_parameter(bare_code(TagsCode::from(error)), tag_in_query(error))
}

/// The code of a refusal by a posting cap, with its wait.
pub fn posting_cap_code(reached: CapReached) -> String {
    let code = bare_code(PostingCapCode::from(reached));
    format!("{code}&{}", wait_in_query(reached.wait()))
}

/// The code of a refusal by the cap on new **Tags**, with the wait.
pub fn tag_cap_code(reached: TagCapReached) -> String {
    let code = bare_code(TagsCode::NewTagCap);
    format!("{code}&{}", tag_wait_in_query(reached))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use axum::http::header;

    use super::*;

    fn location(response: &Response) -> &str {
        response.headers()[header::LOCATION].to_str().unwrap()
    }

    #[test]
    fn a_tag_out_of_shape_travels_back_percent_encoded() {
        let error = TagError::OutOfShape {
            tag: "#Peñón & co".to_owned(),
        };

        assert_eq!(
            location(&tags_refused(&error)),
            "/publicar?error=etiqueta-forma&etiqueta=%23Pe%C3%B1%C3%B3n%20%26%20co"
        );
    }

    #[test]
    fn a_refused_tag_travels_back_percent_encoded() {
        let error = TagError::Unavailable {
            tag: "peñón feo".to_owned(),
        };

        assert_eq!(
            location(&tags_refused(&error)),
            "/publicar?error=etiqueta-no-disponible&etiqueta=pe%C3%B1%C3%B3n%20feo"
        );
    }

    #[test]
    fn only_the_first_40_characters_of_a_tag_out_of_shape_travel_back() {
        let error = TagError::OutOfShape {
            tag: "ñ".repeat(500),
        };

        assert_eq!(
            location(&tags_refused(&error)),
            format!(
                "/publicar?error=etiqueta-forma&etiqueta={}",
                "%C3%B1".repeat(40)
            )
        );
    }
}
