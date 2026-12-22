//! Where the browser is sent after each step of posting a **Solution** that starts from its
//! **Repository** and not from a **Problem's** page (spec #402, "Posting, step by step"): the page
//! that asks for the address, then the form that asks for the rest and the **Problem**.
//!
//! The form is a plain HTML one, so every answer is a `303` to a page of the site. The codes are
//! those of proposing one on a **Problem's** page, so that both ways in say the same, and those
//! about the **Problem**, chosen or new.
//!
//! What was typed travels back to the form in the query string (`typed_in_query.rs`).

use axum::response::Response;
use domain::members::LoginDestination;
use domain::solutions::application::{
    CheckRefusal, NamedSolution, NewProblemRefusal, PublicRepository, SolutionRefusal,
};

use super::address::solution_path;
use super::addressing_outcome;
use super::outcome_codes::{ProblemChoiceCode, ProposalRefusal, SolutionPageNotice};
use super::proposing_outcome::{check_refusal_code, repository_in_query};
use super::refused_fields::RefusedFields;
use super::requests::TypedSolution;
use super::typed_in_query::with_what_was_typed;
use crate::http::redirect::{bare_code, see_other, see_other_with_code};
use crate::http::site_pages;
use crate::problems::{duplicate_in_query, posting_cap_code, problem_refusal_code};

/// The page of the first step, which asks for the address of the **Repository**.
const FIRST_STEP: &str = "/publicar/solucion";

/// The page of the second step, the form.
const SECOND_STEP: &str = "/publicar/solucion/formulario";

/// The id of the part of the form that asks for the **Problem**, which the page gives it, as a
/// fragment.
const PROBLEM_SECTION: &str = "#problema";

/// To the login page, which then leads back to the first step: nobody is logged in.
pub fn log_in_first() -> Response {
    site_pages::log_in_first(Some(LoginDestination::SolutionPostingForm))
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
    to_the_page(solution, SolutionPageNotice::Posted)
}

/// To the page of the **Solution** posted, which says that it and its **Problem** were.
pub fn posted_with_its_problem(solution: &NamedSolution) -> Response {
    to_the_page(solution, SolutionPageNotice::PostedWithProblem)
}

fn to_the_page(solution: &NamedSolution, notice: SolutionPageNotice) -> Response {
    see_other_with_code(&solution_path(solution.number, &solution.name), notice)
}

/// Back to the form for the **Repository** `checked`, or to the first step when there is none, as
/// [`without_a_problem`] does, which asks for a **Problem**: the form named none.
pub fn no_problem_chosen(checked: Option<&PublicRepository>, typed: &TypedSolution) -> Response {
    without_a_problem(checked, &bare_code(ProblemChoiceCode::NoneChosen), typed)
}

/// The same, which says that nobody can see the **Problem**.
pub fn problem_unavailable(checked: Option<&PublicRepository>, typed: &TypedSolution) -> Response {
    without_a_problem(checked, &bare_code(ProblemChoiceCode::Unavailable), typed)
}

/// Back to the form for `repository` with what was `typed`, at its **Problem**, naming why the new
/// one may not be posted. Each code is that of the form at `/publicar` after `problema-`, since the
/// form has a description and a cap of the **Solution's** too.
pub fn new_problem_refused(
    repository: &PublicRepository,
    refusal: NewProblemRefusal,
    typed: &TypedSolution,
) -> Response {
    let error = match refusal {
        NewProblemRefusal::AnotherChosen => "problema-doble".to_owned(),
        NewProblemRefusal::Text(error) => format!("problema-{}", problem_refusal_code(error)),
        NewProblemRefusal::Duplicate(number) => {
            format!("problema-duplicado&{}", duplicate_in_query(number))
        }
        NewProblemRefusal::CapReached(reached) => {
            format!("problema-{}", posting_cap_code(reached))
        }
    };
    without_a_problem(Some(repository), &error, typed)
}

/// Back to the form for the **Repository** `checked` with what was `typed`, at its **Problem**,
/// naming with `error` what is wrong with that; or to the first step, when no usable check is left
/// to show the form for.
fn without_a_problem(
    checked: Option<&PublicRepository>,
    error: &str,
    typed: &TypedSolution,
) -> Response {
    checked.map_or_else(
        || back_to_the_first_step(&bare_code(ProposalRefusal::NoUsableCheck)),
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
    let back_to_the_form = |repository, refused: RefusedFields| {
        see_other(refused_form_path(repository, &refused.in_a_string(), typed))
    };
    match refusal {
        SolutionRefusal::NoUsableCheck => {
            back_to_the_first_step(&bare_code(ProposalRefusal::NoUsableCheck))
        }
        SolutionRefusal::Hidden => back_to_the_first_step(&bare_code(ProposalRefusal::Unavailable)),
        SolutionRefusal::CapReached(reached) => back_to_the_first_step(&posting_cap_code(*reached)),
        SolutionRefusal::Form { repository, error } => {
            back_to_the_form(repository, error.as_ref().into())
        }
        SolutionRefusal::TagCapReached {
            repository,
            reached,
        } => back_to_the_form(repository, (*reached).into()),
        SolutionRefusal::AlreadyAddresses(solution) => already_a_solution(solution),
        SolutionRefusal::AlreadyASolution { solution, .. } => already_a_solution(solution),
    }
}

fn form_path(repository: &PublicRepository) -> String {
    format!("{SECOND_STEP}?{}", repository_in_query(repository))
}

/// The form with an `error` and what was `typed`.
fn refused_form_path(repository: &PublicRepository, error: &str, typed: &TypedSolution) -> String {
    with_what_was_typed(format!("{}&error={error}", form_path(repository)), typed)
}

fn back_to_the_first_step(error: &str) -> Response {
    see_other(format!("{FIRST_STEP}?error={error}"))
}
