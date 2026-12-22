//! Where the browser is sent after a **Member** pressed the pill of a **Problem** or of a
//! **Solution** to cast or withdraw a **Vote** (specs #237 and #402).
//!
//! The pill is a plain HTML form, so every answer is a `303` to a page of the site. The form
//! names where it was with `desde`, from a fixed list, and in a list what narrows it and its page;
//! the address is built here from those and the post's kind and number, never taken from the
//! request, so it cannot become an open redirect. A return to a list or to the home page ends in
//! the id of the post's card, so the browser stays at it.
//!
//! The two kinds are answered alike; only their addresses differ.

use axum::response::Response;
use domain::problems::{PostKind, PostNumber};

use super::address::{problem_number_path, problem_path};
use super::outcome_codes::{HomePageError, PostListPageError, ProblemPageError, VoteCode};
use super::requests::VoteForm;
use crate::http::redirect::{bare_code, percent_encoded, see_other, with_code};
use crate::http::site_pages::HOME_PAGE;
use crate::solutions::{solution_number_path, solution_path};

/// Where the pill was pressed, as its form names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VotedFrom {
    /// A page of the list of the post's kind.
    List(ListPage),
    /// The home page, whose sections show the most voted posts of each kind.
    HomePage,
    /// The post's own page.
    PostPage,
}

/// Which page of which list the card was on: the list in one of its orders, whole or narrowed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ListPage {
    /// By **Votes**, most first, at `?orden=votos`; newest first otherwise.
    by_votes: bool,
    /// The slug of the **Category** that narrows it.
    category: Option<String>,
    /// The **Tag** that narrows it.
    tag: Option<String>,
    /// Its page, when that is not the first.
    page: Option<u32>,
}

impl VotedFrom {
    /// The place `form` names: a list for a `desde` of `lista` or `mas-votados`, the home page for
    /// `inicio`, and the post's page for anything else. What narrows a list is carried as sent, since the list itself
    /// answers a **Category** or a **Tag** it does not hold; a `pagina` that is no page after the
    /// first is left out.
    pub fn from_form(form: &VoteForm) -> Self {
        let by_votes = match form.from.as_str() {
            "lista" => false,
            "mas-votados" => true,
            "inicio" => return Self::HomePage,
            _ => return Self::PostPage,
        };
        let given = |value: &str| (!value.is_empty()).then(|| value.to_owned());
        Self::List(ListPage {
            by_votes,
            category: given(&form.category),
            tag: given(&form.tag),
            page: form.page.parse().ok().filter(|page| *page > 1),
        })
    }
}

impl ListPage {
    /// Its address for posts of `kind`, without a fragment. The parameters come in the order the
    /// frontend's `viewAddress()` writes them.
    fn address(&self, kind: PostKind) -> String {
        let parameters = [
            self.category
                .as_deref()
                .map(|slug| format!("categoria={}", percent_encoded(slug))),
            self.tag
                .as_deref()
                .map(|tag| format!("etiqueta={}", percent_encoded(tag))),
            self.by_votes.then(|| "orden=votos".to_owned()),
            self.page.map(|page| format!("pagina={page}")),
        ];
        let query: Vec<String> = parameters.into_iter().flatten().collect();
        let path = list_path(kind);
        if query.is_empty() {
            path.to_owned()
        } else {
            format!("{path}?{}", query.join("&"))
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
pub fn voted(from: &VotedFrom, on: &VotedOn<'_>) -> Response {
    see_other(back(from, on, None))
}

/// Back where the pill was pressed, which says the **Member** is **Blocked** and whom to write
/// to.
pub fn blocked(from: &VotedFrom, on: &VotedOn<'_>) -> Response {
    see_other(back(from, on, Some(VoteCode::Blocked)))
}

/// To the page of the number the pill named, which renders the `404` page: no post of the kind
/// anyone can see has it, so one hidden while the page was open looks like one that never
/// existed.
pub fn no_post(post: PostNumber) -> Response {
    see_other(number_path(post))
}

/// The list of the posts of `kind`, whole or narrowed.
const fn list_path(kind: PostKind) -> &'static str {
    match kind {
        PostKind::Problem => "/problemas",
        PostKind::Solution => "/soluciones",
    }
}

/// `problema-<number>` or `solucion-<number>`: the id of the post's card in a list.
fn card_id(post: PostNumber) -> String {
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

/// The address of the place `from` names, told why the press was `refused` when it was.
fn back(from: &VotedFrom, on: &VotedOn<'_>, refused: Option<VoteCode>) -> String {
    let post = on.post;
    match from {
        VotedFrom::List(list) => {
            let list = list.address(post.kind);
            let address = match refused {
                Some(code) => with_code(&list, PostListPageError::Vote(code)),
                None => list,
            };
            format!("{address}#{}", card_id(post))
        }
        VotedFrom::HomePage => {
            let address = match refused {
                Some(code) => with_code(HOME_PAGE, HomePageError::Vote(code)),
                None => HOME_PAGE.to_owned(),
            };
            format!("{address}#{}", card_id(post))
        }
        VotedFrom::PostPage => {
            let page = on
                .title
                .map_or_else(|| number_path(post), |title| page_path(post, title));
            match (refused, post.kind) {
                (Some(code), PostKind::Problem) => with_code(&page, ProblemPageError::Vote(code)),
                // Built by hand until the page of a Solution has a set (spec #388).
                (Some(code), PostKind::Solution) => format!("{page}?error={}", bare_code(code)),
                (None, _) => page,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn form(from: &str) -> VoteForm {
        VoteForm {
            from: from.to_owned(),
            category: String::new(),
            tag: String::new(),
            page: String::new(),
        }
    }

    #[test]
    fn desde_names_the_list_in_either_order_or_the_home_page_and_anything_else_is_the_posts_page() {
        for (desde, by_votes) in [("lista", false), ("mas-votados", true)] {
            let list = ListPage {
                by_votes,
                ..ListPage::default()
            };
            assert_eq!(VotedFrom::from_form(&form(desde)), VotedFrom::List(list));
        }
        assert_eq!(VotedFrom::from_form(&form("inicio")), VotedFrom::HomePage);
        for desde in ["", "Lista", "/", "https://otro.example/", "problema"] {
            assert_eq!(
                VotedFrom::from_form(&form(desde)),
                VotedFrom::PostPage,
                "{desde:?}"
            );
        }
    }

    #[test]
    fn a_narrowed_list_of_problems_is_at_its_own_address() {
        let from = VotedFrom::from_form(&VoteForm {
            category: "movilidad".to_owned(),
            ..form("lista")
        });
        let on = VotedOn {
            post: PostNumber::problem(7),
            title: None,
        };

        assert_eq!(
            back(&from, &on, None),
            "/problemas?categoria=movilidad#problema-7"
        );
    }
}
