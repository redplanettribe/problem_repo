//! Where the browser is sent after each step of posting a **Solution** that starts from its
//! **Repository** and not from a **Problem's** page (spec #402, "Posting, step by step"): the page
//! that asks for the address, then the form that asks for the rest and the **Problem**.
//!
//! The form is a plain HTML one, so every answer is a `303` to a page of the site. A refusal names
//! why with a code of [`SolutionPostingPageError`], the first step's, or of
//! [`SolutionPostingFormPageError`], the form's. They nest the groups that proposing one on a
//! **Problem's** page does, so that both ways in say the same.
//!
//! What was typed travels back to the form in the query string (`typed_in_query.rs`).

use axum::response::Response;
use domain::members::LoginDestination;
use domain::problems::CapReached;
use domain::solutions::application::{
    CheckRefusal, NamedSolution, NewProblemRefusal, PublicRepository, SolutionRefusal,
};

use super::address::solution_path;
use super::addressing_outcome;
use super::outcome_codes::{
    NewProblemCode, ProblemChoiceCode, RepositoryCheckCode, SolutionFormCode, SolutionNoticeCode,
    SolutionPageNotice, SolutionPostingFormPageError, SolutionPostingPageError,
    UnusableRepositoryCode,
};
use super::proposing_outcome::repository_in_query;
use super::refused_fields::RefusedFields;
use super::requests::TypedSolution;
use super::typed_in_query::with_what_was_typed;
use crate::http::redirect::{see_other, see_other_with_code, with_code, with_parameter};
use crate::http::site_pages;
use crate::http::wait::wait_in_query;
use crate::problems::duplicate_in_query;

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
    let code = SolutionPostingPageError::Form(SolutionFormCode::Blocked);
    back_to_the_first_step(code, None)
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
    let check_refused = |code| back_to_the_first_step(SolutionPostingPageError::Check(code), None);
    match refusal {
        CheckRefusal::Address(_) => check_refused(RepositoryCheckCode::OtherSite),
        CheckRefusal::ChecksUsedUp(wait) => back_to_the_first_step(
            SolutionPostingPageError::Check(RepositoryCheckCode::ChecksUsedUp),
            Some(wait_in_query(wait)),
        ),
        CheckRefusal::NoPublicRepository => check_refused(RepositoryCheckCode::NoPublicRepository),
        CheckRefusal::HostCouldNotAnswer => check_refused(RepositoryCheckCode::HostCouldNotAnswer),
        CheckRefusal::Hidden => unusable(UnusableRepositoryCode::Unavailable),
        // Only a check made for a Problem answers that the Solution addresses it, or judges the cap
        // on saying so: this one names none.
        CheckRefusal::AlreadyAddresses(number) => {
            see_other(addressing_outcome::addressing_block_path(number))
        }
        CheckRefusal::PostingCapReached(reached) | CheckRefusal::StatementCapReached(reached) => {
            posting_cap_reached(reached)
        }
    }
}

/// Back to the first step, naming why the **Repository** checked cannot be posted.
fn unusable(code: UnusableRepositoryCode) -> Response {
    back_to_the_first_step(SolutionPostingPageError::Repository(code), None)
}

/// Back to the first step, which says which cap on **Solutions** refused the post, with its wait.
fn posting_cap_reached(reached: CapReached) -> Response {
    back_to_the_first_step(
        SolutionPostingPageError::PostingCap(reached.into()),
        Some(wait_in_query(reached.wait())),
    )
}

/// To the page of the **Solution** posted, which says it was.
pub fn posted(solution: &NamedSolution) -> Response {
    to_the_page(
        solution,
        SolutionPageNotice::Post(SolutionNoticeCode::Posted),
    )
}

/// To the page of the **Solution** posted, which says that it and its **Problem** were.
pub fn posted_with_its_problem(solution: &NamedSolution) -> Response {
    to_the_page(
        solution,
        SolutionPageNotice::Post(SolutionNoticeCode::PostedWithProblem),
    )
}

fn to_the_page(solution: &NamedSolution, notice: SolutionPageNotice) -> Response {
    see_other_with_code(&solution_path(solution.number, &solution.name), notice)
}

/// Back to the form for the **Repository** `checked`, or to the first step when there is none, as
/// [`without_a_problem`] does, which asks for a **Problem**: the form named none.
pub fn no_problem_chosen(checked: Option<&PublicRepository>, typed: &TypedSolution) -> Response {
    let code = SolutionPostingFormPageError::Problem(ProblemChoiceCode::NoneChosen);
    without_a_problem(checked, code, None, typed)
}

/// The same, which says that nobody can see the **Problem**.
pub fn problem_unavailable(checked: Option<&PublicRepository>, typed: &TypedSolution) -> Response {
    let code = SolutionPostingFormPageError::Problem(ProblemChoiceCode::Unavailable);
    without_a_problem(checked, code, None, typed)
}

/// Back to the form for `repository` with what was `typed`, at its **Problem**, naming why the new
/// one may not be posted, with the number of a duplicate or the wait of a cap.
pub fn new_problem_refused(
    repository: &PublicRepository,
    refusal: NewProblemRefusal,
    typed: &TypedSolution,
) -> Response {
    let (code, parameter) = match refusal {
        NewProblemRefusal::AnotherChosen => (NewProblemCode::AnotherChosen, None),
        NewProblemRefusal::Text(error) => (error.into(), None),
        NewProblemRefusal::Duplicate(number) => {
            (NewProblemCode::Duplicate, Some(duplicate_in_query(number)))
        }
        NewProblemRefusal::CapReached(reached) => {
            (reached.into(), Some(wait_in_query(reached.wait())))
        }
    };
    let code = SolutionPostingFormPageError::NewProblem(code);
    without_a_problem(Some(repository), code, parameter, typed)
}

/// Back to the form for the **Repository** `checked` with what was `typed`, at its **Problem**, told
/// what is wrong with that and what travels beside the code; or to the first step, when no usable
/// check is left to show the form for.
fn without_a_problem(
    checked: Option<&PublicRepository>,
    code: SolutionPostingFormPageError,
    parameter: Option<String>,
    typed: &TypedSolution,
) -> Response {
    checked.map_or_else(
        || unusable(UnusableRepositoryCode::NoUsableCheck),
        |repository| {
            let refused = with_parameter(with_code(&form_path(repository), code), parameter);
            let form = with_what_was_typed(&refused, typed);
            see_other(format!("{form}{PROBLEM_SECTION}"))
        },
    )
}

/// Where a **Solution** not posted leads: to the form with what was `typed`, when that is what is
/// wrong; to the **Solution** the **Repository** already is, whether or not it addresses the **Problem**;
/// or to the first step, naming why.
pub fn not_posted(refusal: &SolutionRefusal, typed: &TypedSolution) -> Response {
    let back_to_the_form = |repository, refused: RefusedFields| {
        refused.sent_back(
            &form_path(repository),
            SolutionPostingFormPageError::Fields,
            typed,
        )
    };
    match refusal {
        SolutionRefusal::NoUsableCheck => unusable(UnusableRepositoryCode::NoUsableCheck),
        SolutionRefusal::Hidden => unusable(UnusableRepositoryCode::Unavailable),
        SolutionRefusal::CapReached(reached) => posting_cap_reached(*reached),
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

/// To the first step, told `code` and what travels beside it.
fn back_to_the_first_step(code: SolutionPostingPageError, parameter: Option<String>) -> Response {
    see_other(with_parameter(with_code(FIRST_STEP, code), parameter))
}
