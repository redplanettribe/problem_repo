//! Where the browser is sent after a **Member** gave the address of a **Repository** in the
//! block "Proponer una Solución" of a **Problem's** page (spec #333, "Proposing, step by
//! step").
//!
//! The form is a plain HTML one, so every answer is a `303` to a page of the site. A refusal
//! names why with a short code in the query string and returns to the block; the page picks the
//! Spanish copy. The address typed travels back in no URL.

use axum::response::Response;
use domain::solutions::application::{AddressedProblem, CheckRefusal, CheckedRepository};

use crate::http::redirect::{percent_encoded, see_other};
use crate::http::wait::wait_in_query;
use crate::problems::{problem_number_path, problem_path};

/// The id of the block "Proponer una Solución" on a **Problem's** page, which the page gives
/// it, as a fragment.
const PROPOSING_BLOCK: &str = "#proponer";

/// The page that asks a **Member** to accept the **Privacy notice** in force (ADR 0014).
const RECONSENT_PAGE: &str = "/privacidad/aceptar";

/// The block that proposes a **Solution**, on the page of the **Problem** numbered `number`
/// whatever its slug: the page redirects to its current address, or renders the `404` page.
pub fn proposing_block_path(number: i64) -> String {
    format!("{}{PROPOSING_BLOCK}", problem_number_path(number))
}

/// To the second step, with the address of the **Repository** its host gives, so the step finds
/// the check by it.
pub fn checked(checked: &CheckedRepository) -> Response {
    let CheckedRepository {
        problem,
        repository,
    } = checked;
    let page = problem_path(problem.number, &problem.title);
    let address = format!(
        "https://{}/{}",
        repository.host.domain_name(),
        repository.path
    );
    see_other(format!(
        "{page}/proponer?repositorio={}",
        percent_encoded(&address)
    ))
}

/// To the login page, which then leads back to the block: nobody is logged in.
pub fn log_in_first(number: i64) -> Response {
    see_other(format!("/entrar?destino=solucion-para-{number}"))
}

/// To the page that asks the **Member** to accept the **Privacy notice** in force first.
pub fn accept_privacy_notice_first() -> Response {
    see_other(RECONSENT_PAGE.to_owned())
}

/// Back to the block, which says the **Member** is **Blocked** and whom to write to.
pub fn blocked(number: i64, title: &str) -> Response {
    back_to_the_block(number, title, "bloqueado")
}

/// Back to the block, naming why the **Repository** may not be proposed, with the wait when the
/// **Member** used up their checks.
pub fn refused(problem: &AddressedProblem, refusal: CheckRefusal) -> Response {
    let error = match refusal {
        CheckRefusal::Address(_) => "repositorio-otro-sitio".to_owned(),
        CheckRefusal::CapReached(wait) => {
            format!("limite-comprobaciones&{}", wait_in_query(wait))
        }
        CheckRefusal::NoPublicRepository => "repositorio-no-encontrado".to_owned(),
        CheckRefusal::HostCouldNotAnswer => "repositorio-sin-respuesta".to_owned(),
    };
    back_to_the_block(problem.number, &problem.title, &error)
}

/// To the page of the number the form named, which renders the `404` page: no **Problem**
/// anyone can see has it, so one hidden while the page was open looks like one that never
/// existed.
pub fn no_problem(number: i64) -> Response {
    see_other(problem_number_path(number))
}

fn back_to_the_block(number: i64, title: &str, error: &str) -> Response {
    let page = problem_path(number, title);
    see_other(format!("{page}?error={error}{PROPOSING_BLOCK}"))
}
