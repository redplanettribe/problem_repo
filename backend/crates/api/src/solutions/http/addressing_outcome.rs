//! Where the browser is sent after a **Member** said on a **Solution's** page that it addresses
//! another **Problem** (spec #402, "Saying it addresses another Problem, from the Solution's
//! page"): that page again, with the notice or, at its block, why not.
//!
//! The form is a plain HTML one, so every answer is a `303` to a page of the site. A refusal names
//! why with a code of [`AddressingCode`]; that of a cap carries its wait, and that of a **Problem**
//! the **Solution** already addresses its number. The page is named by its current address, since
//! the redirect from a bare number drops the query string.

use axum::response::Response;
use domain::members::{DestinationNumber, LoginDestination};
use domain::solutions::application::StatementRefusal;

use super::address::{solution_number_path, solution_path};
use super::outcome_codes::{
    AddressedProblemCode, AddressingCode, ProblemChoiceCode, SolutionFormCode, SolutionNoticeCode,
    SolutionPageError, SolutionPageNotice,
};
use crate::http::redirect::{see_other, see_other_with_code, with_code, with_parameter};
use crate::http::site_pages;
use crate::http::wait::wait_in_query;

/// The id of the block on a **Solution's** page where a **Member** says that it addresses another
/// **Problem**, which the page gives it, as a fragment.
const ADDRESSING_BLOCK: &str = "#otro-problema";

/// The block on the page of the **Solution** numbered `number`, whatever its slug: the page
/// redirects to its current address, or renders the `404` page.
pub fn addressing_block_path(number: i64) -> String {
    format!("{}{ADDRESSING_BLOCK}", solution_number_path(number))
}

/// To the block on the page of the **Solution** numbered `number` and named `name`.
pub fn to_the_block(number: i64, name: &str) -> Response {
    see_other(format!("{}{ADDRESSING_BLOCK}", solution_path(number, name)))
}

/// To the login page, which then leads back to the block: nobody is logged in.
pub fn log_in_first(number: i64) -> Response {
    let block = DestinationNumber::new(number).map(LoginDestination::AddressingBlock);
    site_pages::log_in_first(block)
}

/// To the page of the **Solution**, which says that it was said to address another **Problem**.
pub fn said(number: i64, name: &str) -> Response {
    see_other_with_code(
        &solution_path(number, name),
        SolutionPageNotice::Post(SolutionNoticeCode::AddressesAnother),
    )
}

/// Back to the block, which asks for a **Problem**: the form named none.
pub fn no_problem_chosen(number: i64, name: &str) -> Response {
    problem_refused(number, name, ProblemChoiceCode::NoneChosen)
}

/// Back to the block, which says that nobody can see the **Problem**.
pub fn problem_unavailable(number: i64, name: &str) -> Response {
    problem_refused(number, name, ProblemChoiceCode::Unavailable)
}

fn problem_refused(number: i64, name: &str, code: ProblemChoiceCode) -> Response {
    back_to_the_block(number, name, AddressingCode::Problem(code), None)
}

/// Back to the block, which says the **Member** is **Blocked** and whom to write to.
pub fn blocked(number: i64, name: &str) -> Response {
    let code = AddressingCode::Form(SolutionFormCode::Blocked);
    back_to_the_block(number, name, code, None)
}

/// Back to the block, naming why the **Solution** may not be said to address the **Problem**
/// numbered `problem`.
pub fn not_said(number: i64, name: &str, problem: i64, refusal: StatementRefusal) -> Response {
    let (code, parameter) = match refusal {
        StatementRefusal::NoSolution => return no_solution(number),
        StatementRefusal::AlreadyAddresses(_) => (
            AddressingCode::Addressed(AddressedProblemCode::AlreadyAddresses),
            format!("problema={problem}"),
        ),
        StatementRefusal::CapReached(reached) => (
            AddressingCode::StatementCap(reached.into()),
            wait_in_query(reached.wait()),
        ),
    };
    back_to_the_block(number, name, code, Some(parameter))
}

/// To the page of the number, which renders the `404` page, or a **Hidden** **Solution** to its
/// poster: none anyone can see has it.
pub fn no_solution(number: i64) -> Response {
    see_other(solution_number_path(number))
}

/// To the block, told `code` and what travels beside it.
fn back_to_the_block(
    number: i64,
    name: &str,
    code: AddressingCode,
    parameter: Option<String>,
) -> Response {
    let page = solution_path(number, name);
    let address = with_code(&page, SolutionPageError::Addressing(code));
    let address = with_parameter(address, parameter);
    see_other(format!("{address}{ADDRESSING_BLOCK}"))
}
