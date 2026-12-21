//! Where the browser is sent after a **Member** pressed the pill of a **Problem** or of a
//! **Solution** to cast or withdraw a **Vote** (specs #237 and #402).
//!
//! The pill is a plain HTML form, so every answer is a `303` to a page of the site. The form
//! names where it was with `desde`, from a fixed list, and the address is built here from that
//! and the post's kind and number, never taken from the request, so it cannot become an open
//! redirect. A return to a list ends in the id of the post's card, so the browser stays at it.
//!
//! The two kinds are answered alike; only their addresses differ.

use axum::response::Response;
use domain::problems::{PostKind, PostNumber};

use super::address::{problem_number_path, problem_path};
use crate::http::redirect::see_other;
use crate::solutions::{solution_number_path, solution_path};

/// The page that asks a **Member** to accept the **Privacy notice** in force (ADR 0014).
const RECONSENT_PAGE: &str = "/privacidad/aceptar";

/// The code a refusal of a **Blocked** **Member** carries, for the page to say so.
const BLOCKED: &str = "voto-bloqueado";

/// Where the pill was pressed, as the form's `desde` names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VotedFrom {
    /// The list of the post's kind, newest first.
    List,
    /// The same list by **Votes**, most first, at `?orden=votos`.
    MostVoted,
    /// The post's own page.
    PostPage,
}

impl VotedFrom {
    /// The place the form's `desde` names by `code`: `lista`, `mas-votados`, or anything else
    /// for the post's page.
    pub fn from_code(code: &str) -> Self {
        match code {
            "lista" => Self::List,
            "mas-votados" => Self::MostVoted,
            _ => Self::PostPage,
        }
    }
}

/// The post a **Vote** was about, as far as its address needs it.
pub struct VotedOn<'a> {
    /// Its kind and public number (ADR 0018).
    pub post: PostNumber,
    /// Its title, or name for a **Solution**, which the slug of its page's address is derived
    /// from, when it is known. Without it, its page is its bare number, which redirects to the
    /// current address and drops the query string.
    pub title: Option<&'a str>,
}

/// Back where the pill was pressed: the **Vote** was cast or withdrawn, or already was.
pub fn voted(from: VotedFrom, on: &VotedOn<'_>) -> Response {
    see_other(back(from, on, None))
}

/// Back where the pill was pressed, which says the **Member** is **Blocked** and whom to write
/// to.
pub fn blocked(from: VotedFrom, on: &VotedOn<'_>) -> Response {
    see_other(back(from, on, Some(BLOCKED)))
}

/// To the login page, which then leads back to the post's page: nobody is logged in.
pub fn log_in_first(post: PostNumber) -> Response {
    see_other(format!("/entrar?destino={}", name_on_the_site(post)))
}

/// To the page that asks the **Member** to accept the **Privacy notice** in force first.
pub fn accept_privacy_notice_first() -> Response {
    see_other(RECONSENT_PAGE.to_owned())
}

/// To the page of the number the pill named, which renders the `404` page: no post of the kind
/// anyone can see has it, so one hidden while the page was open looks like one that never
/// existed.
pub fn no_post(post: PostNumber) -> Response {
    see_other(number_path(post))
}

/// The list of every post of `kind`; that of **Problems** is the site's home page.
const fn list_page(kind: PostKind) -> &'static str {
    match kind {
        PostKind::Problem => "/",
        PostKind::Solution => "/soluciones",
    }
}

/// `problema-<number>` or `solucion-<number>`: the id of the post's card in a list, and the code
/// of its page among the places a login returns to.
fn name_on_the_site(post: PostNumber) -> String {
    let kind = match post.kind {
        PostKind::Problem => "problema",
        PostKind::Solution => "solucion",
    };
    format!("{kind}-{}", post.number)
}

fn number_path(post: PostNumber) -> String {
    match post.kind {
        PostKind::Problem => problem_number_path(post.number),
        PostKind::Solution => solution_number_path(post.number),
    }
}

fn page_path(post: PostNumber, title: &str) -> String {
    match post.kind {
        PostKind::Problem => problem_path(post.number, title),
        PostKind::Solution => solution_path(post.number, title),
    }
}

fn back(from: VotedFrom, on: &VotedOn<'_>, error: Option<&str>) -> String {
    let post = on.post;
    let list = list_page(post.kind).to_owned();
    let card = format!("#{}", name_on_the_site(post));
    let (page, order, card) = match from {
        VotedFrom::List => (list, None, card),
        VotedFrom::MostVoted => (list, Some("orden=votos"), card),
        VotedFrom::PostPage => {
            let page = on
                .title
                .map_or_else(|| number_path(post), |title| page_path(post, title));
            (page, None, String::new())
        }
    };
    let error = error.map(|error| format!("error={error}"));
    let query: Vec<&str> = order.into_iter().chain(error.as_deref()).collect();
    let query = if query.is_empty() {
        String::new()
    } else {
        format!("?{}", query.join("&"))
    };
    format!("{page}{query}{card}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn desde_names_the_list_in_either_order_and_anything_else_is_the_posts_page() {
        assert_eq!(VotedFrom::from_code("lista"), VotedFrom::List);
        assert_eq!(VotedFrom::from_code("mas-votados"), VotedFrom::MostVoted);
        for desde in ["", "Lista", "/", "https://otro.example/", "problema"] {
            assert_eq!(
                VotedFrom::from_code(desde),
                VotedFrom::PostPage,
                "{desde:?}"
            );
        }
    }
}
