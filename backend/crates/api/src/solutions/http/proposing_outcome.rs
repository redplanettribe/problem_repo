//! Where the browser is sent after each step of proposing a **Solution** for a **Problem**: the
//! address of a **Repository** in the block "Proponer una Solución" of the **Problem's** page,
//! then the form that asks for the rest, or the confirmation that a **Solution** already on the
//! site addresses the **Problem** too (spec #333, "Proposing, step by step"); and after undoing it.
//!
//! The form is a plain HTML one, so every answer is a `303` to a page of the site. A refusal
//! names why with a short code in the query string and returns to the block, or, for what was
//! typed in the second step, to that step with the checked address and what was typed
//! (`typed_in_query.rs`); the page picks the Spanish copy.

use axum::response::Response;
use domain::problems::CapReached;
use domain::solutions::application::{
    CheckRefusal, CheckedRepository, ProposalProblem, PublicRepository, SolutionFormError,
    SolutionRefusal, StatementRefusal,
};
use domain::solutions::{SolutionError, WhereToUseError, WithdrawalRefusal};

use super::requests::TypedSolution;
use super::typed_in_query::with_what_was_typed;
use crate::http::redirect::{percent_encoded, see_other};
use crate::http::wait::wait_in_query;
use crate::problems::{
    category_refusal_code, posting_cap_code, problem_number_path, problem_path, tag_cap_code,
    tag_refusal,
};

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
    to_the_page(problem, "aviso=solucion-publicada")
}

/// To the page of the **Problem** a **Solution** was said to address, which says so.
pub fn said(problem: &ProposalProblem) -> Response {
    to_the_page(problem, "aviso=solucion-enlazada")
}

/// Back to the block, naming why a **Solution** may not be said to address `problem`.
pub fn not_said(problem: &ProposalProblem, refusal: StatementRefusal) -> Response {
    let error = match refusal {
        StatementRefusal::NoSolution => UNAVAILABLE.to_owned(),
        StatementRefusal::AlreadyAddresses(number) => already_addresses(number),
        StatementRefusal::CapReached(reached) => statement_cap_code(reached),
    };
    back_to_the_block(problem.number, &problem.title, &error)
}

/// To the page of the **Problem** a **Solution** is no longer said to address, which says so.
pub fn withdrawn(problem: &ProposalProblem) -> Response {
    to_the_page(problem, "aviso=solucion-desenlazada")
}

/// To the page of the **Problem**, naming why the **Solution** is still said to address it. Not
/// to the block, since the button is beside the **Solution**.
pub fn not_withdrawn(problem: &ProposalProblem, refusal: WithdrawalRefusal) -> Response {
    let error = match refusal {
        WithdrawalRefusal::NotTheirs => "error=desenlazar-ajena",
        WithdrawalRefusal::Last => "error=desenlazar-ultima",
    };
    to_the_page(problem, error)
}

/// The same, for a **Solution** nobody can see any more. Not [`UNAVAILABLE`], which the page says
/// at the block, of an address just sent.
pub fn nothing_to_withdraw(problem: &ProposalProblem) -> Response {
    to_the_page(problem, "error=desenlazar-no-disponible")
}

fn to_the_page(problem: &ProposalProblem, outcome: &str) -> Response {
    let page = problem_path(problem.number, &problem.title);
    see_other(format!("{page}?{outcome}"))
}

/// The first step's code of a **Hidden** **Solution**, which says no more than that it is not
/// available.
pub const UNAVAILABLE: &str = "solucion-no-disponible";

/// The first step's code of a **Repository** the **Member** must check again.
pub const NO_USABLE_CHECK: &str = "repositorio-vencido";

/// The code of the **Solution** numbered `number` already addressing the **Problem**.
fn already_addresses(number: i64) -> String {
    format!("ya-atiende&solucion={number}")
}

/// The code of a refusal by the cap on statements, with its wait. Not a posting cap's, since the
/// page says another sentence.
pub fn statement_cap_code(reached: CapReached) -> String {
    let code = match reached {
        CapReached::PerMinute(_) => "limite-enlazar-minuto",
        CapReached::FirstDay(_) => "limite-enlazar-primer-dia",
        // No cap on statements is the whole site's.
        CapReached::PerDay(_) | CapReached::SiteWide(_) => "limite-enlazar-diario",
    };
    format!("{code}&{}", wait_in_query(reached.wait()))
}

/// Where a **Solution** not posted leads: back to the block, naming why, or to the second step,
/// when there is something left to do there, with what was `typed` when that is what is wrong.
pub fn not_posted(
    problem: &ProposalProblem,
    refusal: &SolutionRefusal,
    typed: &TypedSolution,
) -> Response {
    let to_the_block = |error: &str| back_to_the_block(problem.number, &problem.title, error);
    let to_the_form = |repository, error: &str| {
        let form = format!("{}&error={error}", second_step_path(problem, repository));
        see_other(with_what_was_typed(form, typed))
    };
    match refusal {
        SolutionRefusal::NoUsableCheck => to_the_block(NO_USABLE_CHECK),
        SolutionRefusal::AlreadyAddresses(solution) => {
            to_the_block(&already_addresses(solution.number))
        }
        SolutionRefusal::Hidden => to_the_block(UNAVAILABLE),
        SolutionRefusal::CapReached(reached) => to_the_block(&posting_cap_code(*reached)),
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
        SolutionFormError::Categories(error) => category_refusal_code(*error).to_owned(),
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

/// Back to the block, naming why the **Repository** may not be proposed.
pub fn refused(problem: &ProposalProblem, refusal: CheckRefusal) -> Response {
    back_to_the_block(problem.number, &problem.title, &check_refusal_code(refusal))
}

/// The code of a refusal of the first step, with the wait when the **Member** used up their checks
/// or a cap on posting or on statements is reached.
pub fn check_refusal_code(refusal: CheckRefusal) -> String {
    match refusal {
        CheckRefusal::Address(_) => "repositorio-otro-sitio".to_owned(),
        CheckRefusal::ChecksUsedUp(wait) => {
            format!("limite-comprobaciones&{}", wait_in_query(wait))
        }
        CheckRefusal::NoPublicRepository => "repositorio-no-encontrado".to_owned(),
        CheckRefusal::HostCouldNotAnswer => "repositorio-sin-respuesta".to_owned(),
        CheckRefusal::Hidden => UNAVAILABLE.to_owned(),
        CheckRefusal::AlreadyAddresses(number) => already_addresses(number),
        CheckRefusal::StatementCapReached(reached) => statement_cap_code(reached),
        CheckRefusal::PostingCapReached(reached) => posting_cap_code(reached),
    }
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
