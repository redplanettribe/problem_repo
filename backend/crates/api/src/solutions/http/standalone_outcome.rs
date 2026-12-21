//! Where the browser is sent after each step of posting a **Solution** that starts from its
//! **Repository** and not from a **Problem's** page (spec #402, "Posting, step by step"): the page
//! that asks for the address, then the form that asks for the rest and the **Problem**.
//!
//! The form is a plain HTML one, so every answer is a `303` to a page of the site. The codes are
//! those of proposing one on a **Problem's** page, so that both ways in say the same, and the two
//! about the **Problem**.
//!
//! What was typed travels back to the form in the query string, under the names of its fields: a
//! search of the **Problem** is a `GET` of the same form, so the page reads them there already, and
//! no draft is stored (ADR 0019). The request logs of Node and of the API leave it out.

use axum::response::Response;
use domain::solutions::application::{
    CheckRefusal, NamedSolution, PublicRepository, SolutionRefusal,
};

use super::address::solution_path;
use super::addressing_outcome;
use super::proposing_outcome::{
    NO_USABLE_CHECK, UNAVAILABLE, check_refusal_code, form_refusal_code, repository_in_query,
};
use super::requests::TypedSolution;
use crate::http::redirect::{percent_encoded, see_other};
use crate::problems::{posting_cap_code, tag_cap_code};

// The codes about the Problem are those of saying it on a Solution's page.
pub use super::addressing_outcome::{NO_PROBLEM_CHOSEN, PROBLEM_UNAVAILABLE};
// A consent to an older Privacy notice is answered as on a Problem's page.
pub use super::proposing_outcome::accept_privacy_notice_first;

/// The page of the first step, which asks for the address of the **Repository**.
const FIRST_STEP: &str = "/publicar/solucion";

/// The page of the second step, the form.
const SECOND_STEP: &str = "/publicar/solucion/formulario";

/// The id of the part of the form that asks for the **Problem**, which the page gives it, as a
/// fragment.
const PROBLEM_SECTION: &str = "#problema";

/// The longest address the form is sent back to with what was typed. Node refuses a request whose
/// headers pass 16 KiB, address, cookies and `Referer` together; a description of 5,000 letters
/// in Spanish takes about 7 KiB.
const LONGEST_ADDRESS: usize = 10 * 1024;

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
    addressing_outcome::to_the_block(solution.number, &solution.name)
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

/// Back to the form for the **Repository** `checked` with what was `typed`, at its **Problem**,
/// naming with `error` what is wrong with that; or to the first step, when no usable check is left
/// to show the form for.
pub fn without_a_problem(
    checked: Option<&PublicRepository>,
    error: &str,
    typed: &TypedSolution,
) -> Response {
    checked.map_or_else(
        || back_to_the_first_step(NO_USABLE_CHECK),
        |repository| {
            let form = refused_form_path(repository, error, typed);
            see_other(format!("{form}{PROBLEM_SECTION}"))
        },
    )
}

/// Where a **Solution** not posted leads: to the form with what was `typed`, when that is what is
/// wrong; to the **Solution** the **Repository** already is, whether or not it addresses the **Problem**;
/// or to the first step, naming why.
pub fn not_posted(refusal: &SolutionRefusal, typed: &TypedSolution) -> Response {
    let back_to_the_form =
        |repository, error: &str| see_other(refused_form_path(repository, error, typed));
    match refusal {
        SolutionRefusal::NoUsableCheck => back_to_the_first_step(NO_USABLE_CHECK),
        SolutionRefusal::Hidden => back_to_the_first_step(UNAVAILABLE),
        SolutionRefusal::CapReached(reached) => back_to_the_first_step(&posting_cap_code(*reached)),
        SolutionRefusal::Form { repository, error } => {
            back_to_the_form(repository, &form_refusal_code(error))
        }
        SolutionRefusal::TagCapReached {
            repository,
            reached,
        } => back_to_the_form(repository, &tag_cap_code(*reached)),
        SolutionRefusal::AlreadyAddresses(solution) => already_a_solution(solution),
        SolutionRefusal::AlreadyASolution { solution, .. } => already_a_solution(solution),
    }
}

fn form_path(repository: &PublicRepository) -> String {
    format!("{SECOND_STEP}?{}", repository_in_query(repository))
}

/// The form with an `error` and what was `typed`, or with none of the text when it would make the
/// address too long: the page then says how to recover it.
fn refused_form_path(repository: &PublicRepository, error: &str, typed: &TypedSolution) -> String {
    let form = format!("{}&error={error}", form_path(repository));
    let choices = typed
        .categories
        .iter()
        .map(|category| ("category", category.as_str()))
        .chain([("problem", typed.problem.trim())]);
    let text = [
        ("name", typed.name.as_str()),
        ("description", &typed.description),
        ("where_to_use", &typed.where_to_use),
        ("tags", &typed.tags),
        ("q", &typed.searched),
    ];
    let whole = with_fields(form.clone(), text.into_iter().chain(choices.clone()));
    if whole.len() <= LONGEST_ADDRESS {
        return whole;
    }
    let without_the_text = with_fields(form.clone(), choices);
    // Only a body no form of the site sends has choices that long.
    if without_the_text.len() <= LONGEST_ADDRESS {
        without_the_text
    } else {
        form
    }
}

/// `address`, which has a query string, with each of `fields` that is not empty.
fn with_fields<'a>(
    mut address: String,
    fields: impl Iterator<Item = (&'static str, &'a str)>,
) -> String {
    for (name, value) in fields.filter(|(_, value)| !value.is_empty()) {
        address.push_str(&format!("&{name}={}", percent_encoded(value)));
    }
    address
}

fn back_to_the_first_step(error: &str) -> Response {
    see_other(format!("{FIRST_STEP}?error={error}"))
}
