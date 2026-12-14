//! Where the browser is sent after a **Member** sent the form that adds an **Image** to a
//! **Problem**, or the one that deletes it (spec #281, "The API").
//!
//! The form is a plain HTML one, so every answer is a `303` to a page of the site. A refusal
//! sent back to the form names why with a short code in the query string, and the page picks
//! the Spanish copy for it. Pages are named by the **Problem's** current address, number and
//! slug as stored, since a page's own redirect from a bare number drops the query string.
//! Nothing the **Member** typed or sent travels in a URL.

use axum::response::Response;
use domain::images::ImageError;
use domain::images::application::CleaningRefusal;
use domain::problems::{CapReached, Wait};

use crate::http::redirect::see_other;
use crate::problems::{problem_number_path, problem_path};

/// The page that asks a **Member** to accept the **Privacy notice** in force (ADR 0014).
const RECONSENT_PAGE: &str = "/privacidad/aceptar";

/// The **Problem's** page, which says the **Image** was added.
pub fn added(number: i64, title: &str) -> Response {
    let page = problem_path(number, title);
    see_other(format!("{page}?aviso=foto-agregada"))
}

/// The **Problem's** page, which says the **Image** was deleted.
pub fn deleted(number: i64, title: &str) -> Response {
    let page = problem_path(number, title);
    see_other(format!("{page}?aviso=foto-eliminada"))
}

/// The login page, told to come back to the **Problem** once the person is logged in, as for
/// an edit: `problema-<number>` is a destination login already has.
pub fn log_in_first(number: i64) -> Response {
    see_other(format!("/entrar?destino=problema-{number}"))
}

/// The page that asks the **Member** to accept the **Privacy notice** in force first.
pub fn accept_privacy_notice_first() -> Response {
    see_other(RECONSENT_PAGE.to_owned())
}

/// As the edit route answers a **Blocked** **Member**: the edit page, which says they are
/// **Blocked** and whom to write to.
pub fn blocked(number: i64, title: &str) -> Response {
    let page = problem_path(number, title);
    see_other(format!("{page}/editar?error=bloqueado"))
}

/// As the edit route answers a **Hidden** **Problem**: its page, which says a **Hidden**
/// **Problem** cannot be changed.
pub fn hidden(number: i64, title: &str) -> Response {
    let page = problem_path(number, title);
    see_other(format!("{page}?error=edicion-oculto"))
}

/// As the edit route answers a number no **Problem** this **Member** posted has:
/// `/problemas/<number>`, which shows the **Problem** if anyone may see it and renders the `404`
/// page otherwise.
pub fn no_problem(number: i64) -> Response {
    see_other(problem_number_path(number))
}

/// The form, which shows the sentence its read gives: the **Problem** already holds three
/// **Images**.
pub fn full(number: i64, title: &str) -> Response {
    see_other(form_page(number, title))
}

/// The form, which shows the sentence its read gives for the cap that refused the upload. The
/// query names the cap too: `error=limite-sitio` for the whole site's, which closes uploading
/// for everyone; and for the **Member's**, `error=limite-primer-dia` or `error=limite-diario`
/// with the wait until one more fits, as posting's does: `minutos=<n>` under an hour and
/// `horas=<n>` otherwise, rounded up.
pub fn cap_reached(number: i64, title: &str, reached: CapReached) -> Response {
    let page = form_page(number, title);
    let code = match reached {
        CapReached::SiteWide(_) => return see_other(format!("{page}?error=limite-sitio")),
        CapReached::FirstDay(_) => "limite-primer-dia",
        // IMAGE_UPLOAD_CAPS has no cap by the minute, so this answers only the daily one.
        CapReached::PerDay(_) | CapReached::PerMinute(_) => "limite-diario",
    };
    let wait = match reached.wait() {
        Wait::Minutes(minutes) => format!("minutos={minutes}"),
        Wait::Hours(hours) => format!("horas={hours}"),
    };
    see_other(format!("{page}?error={code}&{wait}"))
}

/// The form, naming why the file was not kept: `pesada`, `ilegible` or `ocupado`.
pub fn refused(number: i64, title: &str, refusal: CleaningRefusal) -> Response {
    let code = match refusal {
        CleaningRefusal::TooHeavy => "pesada",
        CleaningRefusal::Unreadable => "ilegible",
        CleaningRefusal::Busy => "ocupado",
    };
    back_to_form(number, title, code)
}

/// The form, naming the rule the description breaks: `descripcion-larga`.
pub fn description_refused(number: i64, title: &str, error: ImageError) -> Response {
    let code = match error {
        ImageError::DescriptionTooLong => "descripcion-larga",
    };
    back_to_form(number, title, code)
}

/// `/problemas/<number>-<slug>/foto`, the form that adds an **Image** to the **Problem**.
fn form_page(number: i64, title: &str) -> String {
    format!("{}/foto", problem_path(number, title))
}

fn back_to_form(number: i64, title: &str, code: &str) -> Response {
    let page = form_page(number, title);
    see_other(format!("{page}?error={code}"))
}
