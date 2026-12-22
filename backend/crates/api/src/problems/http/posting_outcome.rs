//! Where the browser is sent after a **Member** posted the form at `/publicar` (spec #202).
//!
//! The form is a plain HTML one, so every answer is a `303` to a page of the site, and a
//! refusal names why with a short code in the query string, for a duplicate the number of the
//! **Problem** already posted, for a cap the wait, and for a **Tag** out of shape that Tag. The
//! page picks the Spanish copy for the code. Nothing else the Member typed travels in a URL, so
//! the form comes back empty.

use axum::response::Response;
use domain::problems::application::PostedProblem;
use domain::problems::{CapReached, CategoryError, ProblemError, TagCapReached, TagError};

use super::address::problem_path;
use crate::http::redirect::{percent_encoded, see_other};
use crate::http::wait::wait_in_query;

/// The form that posts a **Problem**.
const POSTING_PAGE: &str = "/publicar";

/// The login page, told to come back to the form once the person is logged in. The login
/// pages read `destino`; `publicar` names the posting form.
const LOGIN_PAGE_BACK_TO_POSTING: &str = "/entrar?destino=publicar";

/// The page that asks a **Member** to accept the **Privacy notice** in force (ADR 0014); the
/// Members feature answers what is posted there.
const RECONSENT_PAGE: &str = "/privacidad/aceptar";

/// To the page of the **Problem** the post led to, which says it was posted: the one just
/// stored, or the one the Member posted moments before.
pub fn posted(problem: &PostedProblem) -> Response {
    let page = problem_path(problem.number, &problem.title);
    see_other(format!("{page}?aviso=publicado"))
}

/// To the login page, which then leads back to the form: nobody is logged in.
pub fn log_in_first() -> Response {
    see_other(LOGIN_PAGE_BACK_TO_POSTING.to_owned())
}

/// To the page that asks the **Member** to accept the **Privacy notice** in force first.
pub fn accept_privacy_notice_first() -> Response {
    see_other(RECONSENT_PAGE.to_owned())
}

/// Back to the form, which says the **Member** is **Blocked** and whom to write to.
pub fn blocked() -> Response {
    back_to_posting_page("bloqueado")
}

/// Back to the form, naming the rule what was typed breaks.
pub fn refused(error: ProblemError) -> Response {
    back_to_posting_page(refusal_code(error))
}

/// The code that names the rule of the entity what was typed breaks, which the edit form
/// and the form of a **Solution** with a new **Problem** share with the posting form.
pub const fn refusal_code(error: ProblemError) -> &'static str {
    match error {
        ProblemError::BlankTitle => "titulo",
        ProblemError::TitleTooLong => "titulo-largo",
        ProblemError::BlankDescription => "descripcion",
        ProblemError::DescriptionTooLong => "descripcion-larga",
        ProblemError::PlaceTooLong => "lugar-largo",
    }
}

/// Back to the form, naming the rule the choice of **Categories** breaks.
pub fn categories_refused(error: CategoryError) -> Response {
    back_to_posting_page(category_refusal_code(error))
}

/// The code that names the rule the choice of **Categories** breaks, which the edit form
/// shares with the posting form.
pub const fn category_refusal_code(error: CategoryError) -> &'static str {
    match error {
        CategoryError::NoneChosen => "categoria",
        CategoryError::TooMany => "categorias-demasiadas",
        CategoryError::OtherWithAnother => "categoria-otro",
    }
}

/// How much of a **Tag** out of shape travels back in the URL: a Tag holds at most 30
/// characters, so this shows the person what they typed and bounds the `Location` header.
const NAMED_TAG_CHARACTERS: usize = 40;

/// Back to the form, naming the rule the **Tags** break, and the first **Tag** out of shape.
pub fn tags_refused(error: &TagError) -> Response {
    back_to_posting_page(&tag_refusal(error))
}

/// The code that names the rule the **Tags** break, with the first **Tag** out of shape or
/// refused as `etiqueta=<tag>`, percent-encoded, which the edit form shares with the posting
/// form. A refused Tag is told only that it is not available, never why.
pub fn tag_refusal(error: &TagError) -> String {
    let named = |code: &str, tag: &str| {
        let named: String = tag.chars().take(NAMED_TAG_CHARACTERS).collect();
        format!("{code}&etiqueta={}", percent_encoded(&named))
    };
    match error {
        TagError::OutOfShape { tag } => named("etiqueta-forma", tag),
        TagError::Unavailable { tag } => named("etiqueta-no-disponible", tag),
        TagError::TooMany => "etiquetas-demasiadas".to_owned(),
    }
}

/// Back to the form, which links to the **Problem** numbered `number`: the **Member** posted
/// the same one before.
pub fn duplicate(number: i64) -> Response {
    see_other(format!("{POSTING_PAGE}?error=duplicado&numero={number}"))
}

/// Back to the form, which says which cap refused the post and how long until one more fits,
/// as `minutos=<n>` under an hour and `horas=<n>` otherwise, rounded up (ADR 0019).
pub fn cap_reached(reached: CapReached) -> Response {
    back_to_posting_page(&posting_cap_code(reached))
}

/// The code of a refusal by a posting cap, with its wait, which a post of a **Solution** shares.
pub fn posting_cap_code(reached: CapReached) -> String {
    let outcome = match reached {
        CapReached::SiteWide(_) => "limite-sitio",
        CapReached::PerMinute(_) => "limite-minuto",
        CapReached::FirstDay(_) => "limite-primer-dia",
        CapReached::PerDay(_) => "limite-diario",
    };
    format!("{outcome}&{}", wait_in_query(reached.wait()))
}

/// Back to the form, which says the **Tags** it would create pass the cap on new Tags and how
/// many hours until they fit.
pub fn tag_cap_reached(reached: TagCapReached) -> Response {
    back_to_posting_page(&tag_cap_code(reached))
}

/// The code of a refusal by the cap on new **Tags**, with the wait as `horas=<n>`, which the
/// edit form shares with the posting form.
pub fn tag_cap_code(reached: TagCapReached) -> String {
    format!("limite-etiquetas&horas={}", reached.hours())
}

fn back_to_posting_page(outcome: &str) -> Response {
    see_other(format!("{POSTING_PAGE}?error={outcome}"))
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
