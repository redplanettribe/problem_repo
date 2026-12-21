//! Where the browser is sent after each step of posting a **Solution** that starts from its
//! **Repository** and not from a **Problem's** page (spec #402, "Posting, step by step"): the page
//! that asks for the address, then the form that asks for the rest and the **Problem**.
//!
//! The form is a plain HTML one, so every answer is a `303` to a page of the site. The codes are
//! those of proposing one on a **Problem's** page, so that both ways in say the same, and the two
//! about the **Problem**. Nothing typed travels back in a URL but the checked address.

use axum::response::Response;
use domain::solutions::application::{
    CheckRefusal, NamedSolution, PublicRepository, SolutionRefusal,
};

use super::address::solution_path;
use super::proposing_outcome::{
    NO_USABLE_CHECK, UNAVAILABLE, check_refusal_code, repository_in_query, text_refusal_code,
};
use crate::http::redirect::see_other;
use crate::problems::posting_cap_code;

// A consent to an older Privacy notice is answered as on a Problem's page.
pub use super::proposing_outcome::accept_privacy_notice_first;

/// The page of the first step, which asks for the address of the **Repository**.
const FIRST_STEP: &str = "/publicar/solucion";

/// The page of the second step, the form.
const SECOND_STEP: &str = "/publicar/solucion/formulario";

/// The id of the block on a **Solution's** page where a **Member** says that it addresses another
/// **Problem**, as a fragment.
const ANOTHER_PROBLEM_BLOCK: &str = "#otro-problema";

/// The code of a form with no **Problem** chosen.
pub const NO_PROBLEM_CHOSEN: &str = "problema";

/// The code of a **Problem** nobody can see: **Hidden**, **Removed** or one that never was, which
/// it does not tell apart.
pub const PROBLEM_UNAVAILABLE: &str = "problema-no-disponible";

/// To the login page, which then leads back to the first step: nobody is logged in.
pub fn log_in_first() -> Response {
    see_other("/entrar?destino=publicar-solucion".to_owned())
}

/// Back to the first step, which says the **Member** is **Blocked** and whom to write to.
pub fn blocked() -> Response {
    back_to_the_first_step("bloqueado")
}

/// To the form, with the address of the **Repository** its host gives, so the form finds the
/// check by it.
pub fn checked(repository: &PublicRepository) -> Response {
    see_other(form_path(repository))
}

/// To the page of the **Solution** the **Repository** already is, at the block where a **Member**
/// says that it addresses another **Problem**.
pub fn already_a_solution(solution: &NamedSolution) -> Response {
    let page = solution_path(solution.number, &solution.name);
    see_other(format!("{page}{ANOTHER_PROBLEM_BLOCK}"))
}

/// Back to the first step, naming why the **Repository** may not be posted.
pub fn refused(refusal: CheckRefusal) -> Response {
    back_to_the_first_step(&check_refusal_code(refusal))
}

/// To the page of the **Solution** posted, which says it was.
pub fn posted(solution: &NamedSolution) -> Response {
    let page = solution_path(solution.number, &solution.name);
    see_other(format!("{page}?aviso=solucion-publicada"))
}

/// Back to the form for the **Repository** `checked`, naming with `error` what is wrong with the
/// **Problem**; or to the first step, when no usable check is left to show the form for.
pub fn without_a_problem(checked: Option<&PublicRepository>, error: &str) -> Response {
    checked.map_or_else(
        || back_to_the_first_step(NO_USABLE_CHECK),
        |repository| back_to_the_form(repository, error),
    )
}

/// Where a **Solution** not posted leads: to the form, when what was typed is what is wrong; to
/// the **Solution** the **Repository** already is, whether or not it addresses the **Problem**;
/// or to the first step, naming why.
pub fn not_posted(refusal: &SolutionRefusal) -> Response {
    match refusal {
        SolutionRefusal::NoUsableCheck => back_to_the_first_step(NO_USABLE_CHECK),
        SolutionRefusal::Hidden => back_to_the_first_step(UNAVAILABLE),
        SolutionRefusal::CapReached(reached) => back_to_the_first_step(&posting_cap_code(*reached)),
        SolutionRefusal::Text { repository, error } => {
            back_to_the_form(repository, text_refusal_code(*error))
        }
        SolutionRefusal::AlreadyAddresses(solution) => already_a_solution(solution),
        SolutionRefusal::AlreadyASolution { solution, .. } => already_a_solution(solution),
    }
}

fn form_path(repository: &PublicRepository) -> String {
    format!("{SECOND_STEP}?{}", repository_in_query(repository))
}

fn back_to_the_form(repository: &PublicRepository, error: &str) -> Response {
    see_other(format!("{}&error={error}", form_path(repository)))
}

fn back_to_the_first_step(error: &str) -> Response {
    see_other(format!("{FIRST_STEP}?error={error}"))
}
