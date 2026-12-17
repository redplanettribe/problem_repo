//! Where the browser is sent after a **Member** sent the form that adds an **Image** to a
//! **Problem** or to a **Solution**, or the one that deletes it (spec #281, "The API"; spec
//! #333, "Images, in the second pull request").
//!
//! The form is a plain HTML one, so every answer is a `303` to a page of the site. A refusal
//! sent back to the form names why with a short code in the query string, and the page picks
//! the Spanish copy for it. Pages are named by the post's current address, number and slug as
//! stored, since a page's own redirect from a bare number drops the query string. Nothing the
//! **Member** typed or sent travels in a URL.
//!
//! The two kinds are answered alike. Only the words of the addresses differ, as the site's copy
//! does: a **Problem's** say `foto` where a **Solution's** say `imagen`.

use axum::response::Response;
use domain::images::ImageError;
use domain::images::application::CleaningRefusal;
use domain::problems::{CapReached, PostKind, PostNumber};

use crate::http::redirect::see_other;
use crate::http::wait::wait_in_query;
use crate::problems::{problem_number_path, problem_path};
use crate::solutions::{solution_number_path, solution_path};

/// The page that asks a **Member** to accept the **Privacy notice** in force (ADR 0014).
const RECONSENT_PAGE: &str = "/privacidad/aceptar";

/// The page of the post an **Image** hangs from, at its address as stored.
pub struct PostPage {
    kind: PostKind,
    /// The path of its page, number and slug.
    path: String,
}

impl PostPage {
    /// The page of `post`, whose title, or name for a **Solution**, is `title` as stored.
    pub fn new(post: PostNumber, title: &str) -> Self {
        let path = match post.kind {
            PostKind::Problem => problem_path(post.number, title),
            PostKind::Solution => solution_path(post.number, title),
        };
        Self {
            kind: post.kind,
            path,
        }
    }

    /// The word the addresses and codes of this kind say an **Image** with.
    const fn word(&self) -> &'static str {
        match self.kind {
            PostKind::Problem => "foto",
            PostKind::Solution => "imagen",
        }
    }

    /// `<page>/foto`, or `<page>/imagen`: the form that adds an **Image** to the post.
    fn form(&self) -> String {
        format!("{}/{}", self.path, self.word())
    }

    fn back_to_form(&self, code: &str) -> Response {
        see_other(format!("{}?error={code}", self.form()))
    }
}

/// The post's page, which says the **Image** was added: `aviso=foto-agregada`, or
/// `aviso=imagen-agregada` for a **Solution**.
pub fn added(page: &PostPage) -> Response {
    see_other(format!("{}?aviso={}-agregada", page.path, page.word()))
}

/// The post's page, which says the **Image** was deleted: `aviso=foto-eliminada`, or
/// `aviso=imagen-eliminada` for a **Solution**.
pub fn deleted(page: &PostPage) -> Response {
    see_other(format!("{}?aviso={}-eliminada", page.path, page.word()))
}

/// The login page, told to come back to the post once the person is logged in, as for an
/// edit: `problema-<number>` and `solucion-<number>` are destinations login already has.
pub fn log_in_first(post: PostNumber) -> Response {
    let destination = match post.kind {
        PostKind::Problem => "problema",
        PostKind::Solution => "solucion",
    };
    see_other(format!("/entrar?destino={destination}-{}", post.number))
}

/// The page that asks the **Member** to accept the **Privacy notice** in force first.
pub fn accept_privacy_notice_first() -> Response {
    see_other(RECONSENT_PAGE.to_owned())
}

/// As the edit route answers a **Blocked** **Member**: the edit page, which says they are
/// **Blocked** and whom to write to.
pub fn blocked(page: &PostPage) -> Response {
    see_other(format!("{}/editar?error=bloqueado", page.path))
}

/// As the edit route answers a **Hidden** post: its page, which says a **Hidden** one cannot be
/// changed.
pub fn hidden(page: &PostPage) -> Response {
    see_other(format!("{}?error=edicion-oculto", page.path))
}

/// As the edit route answers a number no post this **Member** posted has: `/problemas/<number>`
/// or `/soluciones/<number>`, which shows the post if anyone may see it and renders the `404`
/// page otherwise.
pub fn no_post(post: PostNumber) -> Response {
    see_other(match post.kind {
        PostKind::Problem => problem_number_path(post.number),
        PostKind::Solution => solution_number_path(post.number),
    })
}

/// The form, which shows the sentence its read gives: the post already holds three **Images**.
pub fn full(page: &PostPage) -> Response {
    see_other(page.form())
}

/// The form, which shows the sentence its read gives for the cap that refused the upload. The
/// query names the cap too: `error=limite-sitio` for the whole site's, which closes uploading
/// for everyone; and for the **Member's**, `error=limite-primer-dia` or `error=limite-diario`
/// with the wait until one more fits, as posting's does: `minutos=<n>` under an hour and
/// `horas=<n>` otherwise, rounded up.
pub fn cap_reached(page: &PostPage, reached: CapReached) -> Response {
    let form = page.form();
    let code = match reached {
        CapReached::SiteWide(_) => return see_other(format!("{form}?error=limite-sitio")),
        CapReached::FirstDay(_) => "limite-primer-dia",
        // IMAGE_UPLOAD_CAPS has no cap by the minute, so this answers only the daily one.
        CapReached::PerDay(_) | CapReached::PerMinute(_) => "limite-diario",
    };
    let wait = wait_in_query(reached.wait());
    see_other(format!("{form}?error={code}&{wait}"))
}

/// The form, naming why the file was not kept: `pesada`, `ilegible` or `ocupado`.
pub fn refused(page: &PostPage, refusal: CleaningRefusal) -> Response {
    let code = match refusal {
        CleaningRefusal::TooHeavy => "pesada",
        CleaningRefusal::Unreadable => "ilegible",
        CleaningRefusal::Busy => "ocupado",
    };
    page.back_to_form(code)
}

/// The form, naming the rule the description breaks: `descripcion-larga`.
pub fn description_refused(page: &PostPage, error: ImageError) -> Response {
    let code = match error {
        ImageError::DescriptionTooLong => "descripcion-larga",
    };
    page.back_to_form(code)
}
