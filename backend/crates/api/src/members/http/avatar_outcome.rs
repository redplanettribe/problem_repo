//! Where the browser is sent after a **Member** sent the form on `/perfil` that sets their
//! **Avatar**, or pressed "Quitar la foto" (spec #281, "The API").
//!
//! Both are plain HTML forms, so every answer is a `303`. A refusal names why with a short
//! code in the query string, and `/perfil` picks the Spanish copy for it, in the row of the
//! **Avatar**. Nothing the **Member** sent travels in a URL.

use axum::response::Response;
use domain::images::application::CleaningRefusal;
use domain::problems::{CapReached, Wait};

use crate::http::redirect::see_other;

/// The page of the **Member's** own data, where the **Avatar** is set and removed.
const PROFILE_PAGE: &str = "/perfil";

/// The page with the form that asks for a code, where the private pages send a person who is
/// not logged in.
const LOGIN_PAGE: &str = "/entrar";

/// The page that asks a **Member** to accept the **Privacy notice** in force (ADR 0014).
const RECONSENT_PAGE: &str = "/privacidad/aceptar";

/// `/perfil`, which says the **Avatar** was saved.
pub fn saved() -> Response {
    see_other(format!("{PROFILE_PAGE}?aviso=foto-guardada"))
}

/// `/perfil`, with the **Avatar** removed or none to remove.
pub fn removed() -> Response {
    see_other(PROFILE_PAGE.to_owned())
}

/// The login page: nobody is logged in, or the **Member** left the site meanwhile.
pub fn log_in_first() -> Response {
    see_other(LOGIN_PAGE.to_owned())
}

/// The page that asks the **Member** to accept the **Privacy notice** in force first.
pub fn accept_privacy_notice_first() -> Response {
    see_other(RECONSENT_PAGE.to_owned())
}

/// `/perfil` with `error=bloqueado`: a **Blocked** **Member** may remove their **Avatar**, not
/// set one.
pub fn blocked() -> Response {
    back_to_profile("bloqueado")
}

/// `/perfil` naming why the file was not kept: `pesada`, `ilegible` or `ocupado`, the codes the
/// form that adds an **Image** uses.
pub fn refused(refusal: CleaningRefusal) -> Response {
    back_to_profile(match refusal {
        CleaningRefusal::TooHeavy => "pesada",
        CleaningRefusal::Unreadable => "ilegible",
        CleaningRefusal::Busy => "ocupado",
    })
}

/// `/perfil` naming the cap that refused the change: `error=limite-sitio` for the whole site's,
/// which closes uploading for everyone; `error=limite-diario` for the **Member's**, with the
/// wait until one more fits, `minutos=<n>` under an hour and `horas=<n>` otherwise, rounded up.
pub fn cap_reached(reached: CapReached) -> Response {
    let CapReached::SiteWide(_) = reached else {
        // AVATAR_CHANGE_CAPS allows 3 a day, the first day too, and none by the minute, so
        // every cap of the Member's is the daily one.
        let wait = match reached.wait() {
            Wait::Minutes(minutes) => format!("minutos={minutes}"),
            Wait::Hours(hours) => format!("horas={hours}"),
        };
        return see_other(format!("{PROFILE_PAGE}?error=limite-diario&{wait}"));
    };
    back_to_profile("limite-sitio")
}

fn back_to_profile(code: &str) -> Response {
    see_other(format!("{PROFILE_PAGE}?error={code}"))
}
