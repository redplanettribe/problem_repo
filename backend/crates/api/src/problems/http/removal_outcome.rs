//! Where the browser is sent after a **Member** pressed "Sí, eliminar" on a **Problem** they
//! posted (spec #249).
//!
//! The confirmation page is a plain HTML form, so every answer is a `303` to a page of the
//! site, built here from the **Problem's** number, never taken from the request.

use axum::response::Response;
use domain::problems::PostNumber;

use super::address::problem_number_path;
use crate::http::redirect::see_other;
use crate::http::site_pages::log_in_to_return_to;

/// The home page, which says "Tu problema fue eliminado.".
const REMOVED: &str = "/?aviso=problema-eliminado";

/// To the home page, which says the **Problem** was removed: it was, now or by an earlier press.
pub fn removed() -> Response {
    see_other(REMOVED.to_owned())
}

/// To the login page, which then leads back to the **Problem's** page: nobody is logged in.
pub fn log_in_first(number: i64) -> Response {
    log_in_to_return_to(PostNumber::problem(number))
}

/// To the page of the number, which shows the **Problem** if anyone may see it and renders
/// the `404` page otherwise: no **Problem** the **Member** posted has it.
pub fn no_problem(number: i64) -> Response {
    see_other(problem_number_path(number))
}
