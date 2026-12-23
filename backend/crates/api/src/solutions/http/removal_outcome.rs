//! Where the browser is sent after a **Member** pressed "Sí, eliminar" on a **Solution** they
//! posted (spec #333), in the shape of a **Problem's** removal.
//!
//! The confirmation page is a plain HTML form, so every answer is a `303` to a page of the
//! site.

use axum::response::Response;

use crate::http::redirect::see_other_with_code;
use crate::http::site_pages::HOME_PAGE;
use crate::problems::HomePageNotice;

// These two lead where an edit's do.
pub use super::edit_outcome::{log_in_first, no_solution};

/// To the home page, which says the **Solution** was removed: it was, now or by an earlier press.
pub fn removed() -> Response {
    see_other_with_code(HOME_PAGE, HomePageNotice::SolutionRemoved)
}
