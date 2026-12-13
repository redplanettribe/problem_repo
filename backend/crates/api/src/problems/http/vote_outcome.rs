//! Where the browser is sent after a **Member** pressed the pill of a **Problem** to cast or
//! withdraw a **Vote** (spec #237).
//!
//! The pill is a plain HTML form, so every answer is a `303` to a page of the site. The form
//! names where it was with `desde`, from a fixed list, and the address is built here from that
//! and the **Problem's** number, never taken from the request, so it cannot become an open
//! redirect. A return to the list ends in the id of the **Problem's** card, so the browser
//! stays at it.

use axum::response::Response;

use super::address::{problem_number_path, problem_path};
use crate::http::redirect::see_other;

/// The list of **Problems**, the site's home page.
const LIST_PAGE: &str = "/";

/// The page that asks a **Member** to accept the **Privacy notice** in force (ADR 0014).
const RECONSENT_PAGE: &str = "/privacidad/aceptar";

/// The code a refusal of a **Blocked** **Member** carries, for the page to say so.
const BLOCKED: &str = "voto-bloqueado";

/// Where the pill was pressed, as the form's `desde` names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VotedFrom {
    /// The list, newest first.
    List,
    /// The list by **Votes**, most first, at `?orden=votos`.
    MostVoted,
    /// The **Problem's** own page.
    ProblemPage,
}

impl VotedFrom {
    /// The place `desde` names: `lista`, `mas-votados`, or anything else for the **Problem's**
    /// page.
    pub fn from_desde(desde: &str) -> Self {
        match desde {
            "lista" => Self::List,
            "mas-votados" => Self::MostVoted,
            _ => Self::ProblemPage,
        }
    }
}

/// The **Problem** a **Vote** was about, as far as its address needs it.
pub struct VotedOn<'a> {
    /// Its public number (ADR 0018).
    pub number: i64,
    /// Its title, which the slug of its page's address is derived from, when it is known.
    /// Without it, its page is its bare number, which redirects to the current address and
    /// drops the query string.
    pub title: Option<&'a str>,
}

/// Back where the pill was pressed: the **Vote** was cast or withdrawn, or already was.
pub fn voted(from: VotedFrom, problem: &VotedOn<'_>) -> Response {
    see_other(back(from, problem, None))
}

/// Back where the pill was pressed, which says the **Member** is **Blocked** and whom to write
/// to.
pub fn blocked(from: VotedFrom, problem: &VotedOn<'_>) -> Response {
    see_other(back(from, problem, Some(BLOCKED)))
}

/// To the login page, which then leads back to the **Problem's** page: nobody is logged in.
pub fn log_in_first(number: i64) -> Response {
    see_other(format!("/entrar?destino=problema-{number}"))
}

/// To the page that asks the **Member** to accept the **Privacy notice** in force first.
pub fn accept_privacy_notice_first() -> Response {
    see_other(RECONSENT_PAGE.to_owned())
}

/// To the page of the number the pill named, which renders the `404` page: no **Problem**
/// anyone can see has it, so one hidden while the page was open looks like one that never
/// existed.
pub fn no_problem(number: i64) -> Response {
    see_other(problem_number_path(number))
}

fn back(from: VotedFrom, problem: &VotedOn<'_>, error: Option<&str>) -> String {
    let number = problem.number;
    let mut query = Vec::new();
    let page = match from {
        VotedFrom::List => LIST_PAGE.to_owned(),
        VotedFrom::MostVoted => {
            query.push("orden=votos".to_owned());
            LIST_PAGE.to_owned()
        }
        VotedFrom::ProblemPage => problem.title.map_or_else(
            || problem_number_path(number),
            |title| problem_path(number, title),
        ),
    };
    if let Some(error) = error {
        query.push(format!("error={error}"));
    }
    let query = if query.is_empty() {
        String::new()
    } else {
        format!("?{}", query.join("&"))
    };
    let card = match from {
        VotedFrom::List | VotedFrom::MostVoted => format!("#problema-{number}"),
        VotedFrom::ProblemPage => String::new(),
    };
    format!("{page}{query}{card}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn desde_names_the_list_in_either_order_and_anything_else_is_the_problems_page() {
        assert_eq!(VotedFrom::from_desde("lista"), VotedFrom::List);
        assert_eq!(VotedFrom::from_desde("mas-votados"), VotedFrom::MostVoted);
        for desde in ["", "Lista", "/", "https://otro.example/", "problema"] {
            assert_eq!(
                VotedFrom::from_desde(desde),
                VotedFrom::ProblemPage,
                "{desde:?}"
            );
        }
    }
}
