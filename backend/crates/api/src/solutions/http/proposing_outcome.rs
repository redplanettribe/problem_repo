//! Where the browser is sent after each step of proposing a **Solution** for a **Problem**: the
//! address of a **Repository** in the block "Proponer una Solución" of the **Problem's** page,
//! then the form that asks for the rest, or the confirmation that a **Solution** already on the
//! site addresses the **Problem** too (spec #333, "Proposing, step by step"); and after undoing it.
//!
//! The form is a plain HTML one, so every answer is a `303` to a page of the site. A refusal
//! names why with a code of [`ProposingCode`] and returns to the block, or, for what was typed in
//! the second step, to that step with a code of its own, the checked address and what was typed
//! (`typed_in_query.rs`); undoing it is refused at the top of the page, with a [`WithdrawalCode`].
//! The page picks the Spanish copy. The code of a cap carries its wait, and that of a **Solution**
//! that already addresses the **Problem** its number.

use axum::response::Response;
use domain::members::{DestinationNumber, LoginDestination};
use domain::problems::{CapReached, Wait};
use domain::solutions::application::{
    CheckRefusal, CheckedRepository, ProposalProblem, PublicRepository, SolutionFormError,
    SolutionRefusal, StatementRefusal,
};
use domain::solutions::{SolutionError, WhereToUseError, WithdrawalRefusal};

use super::outcome_codes::{
    ProposalRefusal, ProposingCode, RepositoryCheckCode, SolutionFormCode, StatementCapCode,
    WithdrawalCode,
};
use super::requests::TypedSolution;
use super::typed_in_query::with_what_was_typed;
use crate::http::redirect::{
    OutcomeCode, bare_code, percent_encoded, see_other, see_other_with_code, with_code,
    with_parameter,
};
use crate::http::site_pages;
use crate::http::wait::wait_in_query;
use crate::problems::{
    ProblemPageError, ProblemPageNotice, category_refusal_code, problem_number_path, problem_path,
    tag_cap_code, tag_refusal,
};

/// The id of the block "Proponer una Solución" on a **Problem's** page, which the page gives
/// it, as a fragment.
const PROPOSING_BLOCK: &str = "#proponer";

/// The block that proposes a **Solution**, on the page of the **Problem** numbered `number`
/// whatever its slug: the page redirects to its current address, or renders the `404` page.
pub fn proposing_block_path(number: i64) -> String {
    format!("{}{PROPOSING_BLOCK}", problem_number_path(number))
}

/// To the second step, with the address of the **Repository** its host gives, so the step finds
/// the check by it.
pub fn checked(checked: &CheckedRepository) -> Response {
    see_other(second_step_path(&checked.problem, &checked.repository))
}

/// The second step of proposing `repository` for `problem`.
fn second_step_path(problem: &ProposalProblem, repository: &PublicRepository) -> String {
    let page = problem_path(problem.number, &problem.title);
    format!("{page}/proponer?{}", repository_in_query(repository))
}

/// `repository` as the query string of a second step carries it, by the address its host gives.
pub fn repository_in_query(repository: &PublicRepository) -> String {
    let address = format!(
        "https://{}/{}",
        repository.host.domain_name(),
        repository.path
    );
    format!("repositorio={}", percent_encoded(&address))
}

/// To the page of the **Problem** the **Solution** was posted for, which says it was posted.
pub fn posted(problem: &ProposalProblem) -> Response {
    to_the_page(problem, ProblemPageNotice::SolutionPosted)
}

/// To the page of the **Problem** a **Solution** was said to address, which says so.
pub fn said(problem: &ProposalProblem) -> Response {
    to_the_page(problem, ProblemPageNotice::SolutionAddresses)
}

/// Back to the block, naming why a **Solution** may not be said to address `problem`.
pub fn not_said(problem: &ProposalProblem, refusal: StatementRefusal) -> Response {
    let refused = match refusal {
        StatementRefusal::NoSolution => Refused::proposal(ProposalRefusal::Unavailable),
        StatementRefusal::AlreadyAddresses(number) => Refused::already_addresses(number),
        StatementRefusal::CapReached(reached) => Refused::statement_cap(reached),
    };
    back_to_the_block(problem.number, &problem.title, refused)
}

/// To the page of the **Problem** a **Solution** is no longer said to address, which says so.
pub fn withdrawn(problem: &ProposalProblem) -> Response {
    to_the_page(problem, ProblemPageNotice::SolutionWithdrawn)
}

/// To the page of the **Problem**, naming why the **Solution** is still said to address it. Not
/// to the block, since the button is beside the **Solution**.
pub fn not_withdrawn(problem: &ProposalProblem, refusal: WithdrawalRefusal) -> Response {
    to_the_page(problem, ProblemPageError::Withdrawal(refusal.into()))
}

/// The same, for a **Solution** nobody can see any more.
pub fn nothing_to_withdraw(problem: &ProposalProblem) -> Response {
    to_the_page(
        problem,
        ProblemPageError::Withdrawal(WithdrawalCode::Unavailable),
    )
}

fn to_the_page(problem: &ProposalProblem, code: impl OutcomeCode) -> Response {
    see_other_with_code(&problem_path(problem.number, &problem.title), code)
}

/// Why the block is shown again: the code, and what travels beside it.
struct Refused {
    code: ProposingCode,
    parameter: Option<String>,
}

impl Refused {
    /// `code`, with nothing beside it.
    const fn alone(code: ProposingCode) -> Self {
        Self {
            code,
            parameter: None,
        }
    }

    const fn check(code: RepositoryCheckCode) -> Self {
        Self::alone(ProposingCode::Check(code))
    }

    const fn proposal(code: ProposalRefusal) -> Self {
        Self::alone(ProposingCode::Proposal(code))
    }

    /// The **Solution** numbered `number` already addresses the **Problem**.
    fn already_addresses(number: i64) -> Self {
        Self {
            code: ProposingCode::Proposal(ProposalRefusal::AlreadyAddresses),
            parameter: Some(format!("solucion={number}")),
        }
    }

    /// The **Member** used up their checks, and must `wait` until one more fits.
    fn checks_used_up(wait: Wait) -> Self {
        Self {
            code: ProposingCode::Check(RepositoryCheckCode::ChecksUsedUp),
            parameter: Some(wait_in_query(wait)),
        }
    }

    fn statement_cap(reached: CapReached) -> Self {
        Self {
            code: ProposingCode::StatementCap(reached.into()),
            parameter: Some(wait_in_query(reached.wait())),
        }
    }

    fn posting_cap(reached: CapReached) -> Self {
        Self {
            code: ProposingCode::PostingCap(reached.into()),
            parameter: Some(wait_in_query(reached.wait())),
        }
    }
}

impl From<CheckRefusal> for Refused {
    fn from(refusal: CheckRefusal) -> Self {
        match refusal {
            CheckRefusal::Address(_) => Self::check(RepositoryCheckCode::OtherSite),
            CheckRefusal::ChecksUsedUp(wait) => Self::checks_used_up(wait),
            CheckRefusal::NoPublicRepository => {
                Self::check(RepositoryCheckCode::NoPublicRepository)
            }
            CheckRefusal::HostCouldNotAnswer => {
                Self::check(RepositoryCheckCode::HostCouldNotAnswer)
            }
            CheckRefusal::Hidden => Self::proposal(ProposalRefusal::Unavailable),
            CheckRefusal::AlreadyAddresses(number) => Self::already_addresses(number),
            CheckRefusal::StatementCapReached(reached) => Self::statement_cap(reached),
            CheckRefusal::PostingCapReached(reached) => Self::posting_cap(reached),
        }
    }
}

/// Where a **Solution** not posted leads: back to the block, naming why, or to the second step,
/// when there is something left to do there, with what was `typed` when that is what is wrong.
pub fn not_posted(
    problem: &ProposalProblem,
    refusal: &SolutionRefusal,
    typed: &TypedSolution,
) -> Response {
    let to_the_block = |refused| back_to_the_block(problem.number, &problem.title, refused);
    let to_the_form = |repository, error: &str| {
        let form = format!("{}&error={error}", second_step_path(problem, repository));
        see_other(with_what_was_typed(form, typed))
    };
    match refusal {
        SolutionRefusal::NoUsableCheck => {
            to_the_block(Refused::proposal(ProposalRefusal::NoUsableCheck))
        }
        SolutionRefusal::AlreadyAddresses(solution) => {
            to_the_block(Refused::already_addresses(solution.number))
        }
        SolutionRefusal::Hidden => to_the_block(Refused::proposal(ProposalRefusal::Unavailable)),
        SolutionRefusal::CapReached(reached) => to_the_block(Refused::posting_cap(*reached)),
        SolutionRefusal::Form { repository, error } => {
            to_the_form(repository, &form_refusal_code(error))
        }
        SolutionRefusal::TagCapReached {
            repository,
            reached,
        } => to_the_form(repository, &tag_cap_code(*reached)),
        // The second step is where an existing Solution may be said to address the Problem.
        SolutionRefusal::AlreadyASolution { repository, .. } => {
            see_other(second_step_path(problem, repository))
        }
    }
}

/// The code that names the rule what was typed or ticked in the form breaks: of the text, or, with
/// the codes of a **Problem's** form, of the **Categories** or the **Tags**, naming the first Tag to
/// change.
pub fn form_refusal_code(error: &SolutionFormError) -> String {
    match error {
        SolutionFormError::Text(error) => text_refusal_code(*error).to_owned(),
        SolutionFormError::Categories(error) => category_refusal_code(*error),
        SolutionFormError::Tags(error) => tag_refusal(error),
    }
}

const fn text_refusal_code(error: SolutionError) -> &'static str {
    match error {
        SolutionError::BlankName => "nombre",
        SolutionError::NameTooLong => "nombre-largo",
        SolutionError::BlankDescription => "descripcion",
        SolutionError::DescriptionTooLong => "descripcion-larga",
        SolutionError::WhereToUse(error) => match error {
            WhereToUseError::SpaceOrControlCharacter => "uso-espacios",
            WhereToUseError::NotHttps => "uso-https",
            WhereToUseError::Credentials => "uso-credenciales",
            WhereToUseError::IpAddress => "uso-ip",
            WhereToUseError::NotADomainName => "uso-dominio",
            WhereToUseError::TooLong => "uso-largo",
        },
    }
}

/// To the login page, which then leads back to the block: nobody is logged in.
pub fn log_in_first(number: i64) -> Response {
    let block = DestinationNumber::new(number).map(LoginDestination::ProposingBlock);
    site_pages::log_in_first(block)
}

/// Back to the block, which says the **Member** is **Blocked** and whom to write to.
pub fn blocked(number: i64, title: &str) -> Response {
    let code = ProposingCode::Form(SolutionFormCode::Blocked);
    back_to_the_block(number, title, Refused::alone(code))
}

/// Back to the block, naming why the **Repository** may not be proposed.
pub fn refused(problem: &ProposalProblem, refusal: CheckRefusal) -> Response {
    back_to_the_block(problem.number, &problem.title, refusal.into())
}

/// To the page of the number the form named, which renders the `404` page: no **Problem**
/// anyone can see has it, so one hidden while the page was open looks like one that never
/// existed.
pub fn no_problem(number: i64) -> Response {
    see_other(problem_number_path(number))
}

fn back_to_the_block(number: i64, title: &str, refused: Refused) -> Response {
    let page = problem_path(number, title);
    let address = with_code(&page, ProblemPageError::Proposing(refused.code));
    let address = with_parameter(address, refused.parameter);
    see_other(format!("{address}{PROPOSING_BLOCK}"))
}

// What the pages of a Solution's forms that have no set yet take as strings (spec #388).

/// The code of a refusal of the first step, with what travels beside it.
pub fn check_refusal_code(refusal: CheckRefusal) -> String {
    let refused = Refused::from(refusal);
    with_parameter(bare_code(refused.code), refused.parameter)
}

/// The code of a refusal by the cap on statements, with its wait.
pub fn statement_cap_code(reached: CapReached) -> String {
    let code = bare_code(StatementCapCode::from(reached));
    format!("{code}&{}", wait_in_query(reached.wait()))
}
