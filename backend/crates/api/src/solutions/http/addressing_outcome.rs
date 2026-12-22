//! Where the browser is sent after a **Member** said on a **Solution's** page that it addresses
//! another **Problem** (spec #402, "Saying it addresses another Problem, from the Solution's
//! page"): that page again, with the notice or, at its block, why not.
//!
//! The form is a plain HTML one, so every answer is a `303` to a page of the site. The codes are
//! those of saying it on a **Problem's** page, and the two about the **Problem** those of posting
//! a **Solution** that starts from its **Repository**. The page is named by its current address,
//! since the redirect from a bare number drops the query string.

use axum::response::Response;
use domain::members::{DestinationNumber, LoginDestination};
use domain::solutions::application::StatementRefusal;

use super::address::{solution_number_path, solution_path};
use super::proposing_outcome::statement_cap_code;
use crate::http::redirect::see_other;
use crate::http::site_pages;

pub use crate::http::site_pages::accept_privacy_notice_first;

/// The id of the block on a **Solution's** page where a **Member** says that it addresses another
/// **Problem**, which the page gives it, as a fragment.
const ADDRESSING_BLOCK: &str = "#otro-problema";

/// The code of a form with no **Problem** chosen.
pub const NO_PROBLEM_CHOSEN: &str = "problema";

/// The code of a **Problem** nobody can see: **Hidden**, **Removed** or one that never was, which
/// it does not tell apart.
pub const PROBLEM_UNAVAILABLE: &str = "problema-no-disponible";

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
    let page = solution_path(number, name);
    see_other(format!("{page}?aviso=solucion-enlazada"))
}

/// Back to the block, which asks for a **Problem**: the form named none.
pub fn no_problem_chosen(number: i64, name: &str) -> Response {
    back_to_the_block(number, name, NO_PROBLEM_CHOSEN)
}

/// Back to the block, which says that nobody can see the **Problem**.
pub fn problem_unavailable(number: i64, name: &str) -> Response {
    back_to_the_block(number, name, PROBLEM_UNAVAILABLE)
}

/// Back to the block, which says the **Member** is **Blocked** and whom to write to.
pub fn blocked(number: i64, name: &str) -> Response {
    back_to_the_block(number, name, "bloqueado")
}

/// Back to the block, naming why the **Solution** may not be said to address the **Problem**
/// numbered `problem`.
pub fn not_said(number: i64, name: &str, problem: i64, refusal: StatementRefusal) -> Response {
    let error = match refusal {
        StatementRefusal::NoSolution => return no_solution(number),
        StatementRefusal::AlreadyAddresses(_) => format!("ya-atiende&problema={problem}"),
        StatementRefusal::CapReached(reached) => statement_cap_code(reached),
    };
    back_to_the_block(number, name, &error)
}

/// To the page of the number, which renders the `404` page, or a **Hidden** **Solution** to its
/// poster: none anyone can see has it.
pub fn no_solution(number: i64) -> Response {
    see_other(solution_number_path(number))
}

fn back_to_the_block(number: i64, name: &str, error: &str) -> Response {
    let page = solution_path(number, name);
    see_other(format!("{page}?error={error}{ADDRESSING_BLOCK}"))
}
