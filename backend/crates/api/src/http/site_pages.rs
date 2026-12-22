//! The pages of the site more than one feature sends a browser to: the home page, the login page,
//! which remembers where the person was going, and the page that asks a **Member** to accept the **Privacy
//! notice** in force. A feature's own pages stay in that feature.

use axum::response::Response;
use domain::members::{DestinationNumber, LoginDestination};
use domain::problems::{PostKind, PostNumber};

use super::redirect::see_other;

/// The home page. It is here since several features lead to it: logging in and **Leaving the site**,
/// removing a post of either kind, and pressing the pill of one of its cards.
pub const HOME_PAGE: &str = "/";

/// The page with the form that asks for a **Login code**, where a person who is not logged in is
/// sent.
pub const LOGIN_PAGE: &str = "/entrar";

/// The page that asks a **Member** to accept the **Privacy notice** in force, after a material
/// change to it (ADR 0014).
pub const RECONSENT_PAGE: &str = "/privacidad/aceptar";

/// To the login page, which then leads to `destination`, or to the home page without one: nobody
/// is logged in.
pub fn log_in_first(destination: Option<LoginDestination>) -> Response {
    see_other(destination.map_or_else(
        || LOGIN_PAGE.to_owned(),
        |destination| format!("{LOGIN_PAGE}?{}", destination_in_query(destination)),
    ))
}

/// To the login page, which then leads back to the page of `post`: nobody is logged in.
pub fn log_in_to_return_to(post: PostNumber) -> Response {
    let page = match post.kind {
        PostKind::Problem => LoginDestination::ProblemPage,
        PostKind::Solution => LoginDestination::SolutionPage,
    };
    log_in_first(DestinationNumber::new(post.number).map(page))
}

/// `destination` as the query string of the login page carries it. Its code comes from a fixed
/// list, so it needs no encoding.
pub fn destination_in_query(destination: LoginDestination) -> String {
    format!("destino={}", destination.code())
}

/// To the page that asks the **Member** to accept the **Privacy notice** in force first.
pub fn accept_privacy_notice_first() -> Response {
    see_other(RECONSENT_PAGE.to_owned())
}
