//! The HTTP adapter: the routes of proposing a **Solution** for a **Problem**, of posting one that
//! starts from its **Repository**, of saying that one addresses another **Problem**, of casting and withdrawing a **Vote** on one,
//! and of reading, editing and removing **Solutions**, their request and response DTOs, a **Solution's** address on
//! the site, and where the browser is sent after each form.
//!
//! This layer hands a check, a post, an edit, a **Vote** and a removal to their use cases with
//! `infrastructure`'s adapters and calls its read queries; nothing flows the other way.

mod address;
mod addressing_outcome;
mod edit_outcome;
mod outcome_codes;
mod proposing_outcome;
mod refused_fields;
mod removal_outcome;
mod requests;
mod responses;
mod routes;
mod standalone_outcome;
mod standalone_routes;
mod typed_in_query;

pub use address::{solution_number_path, solution_path};
pub use addressing_outcome::addressing_block_path;
pub use outcome_codes::{
    ProposingCode, SolutionEditPageError, SolutionFormCode, SolutionNoticeCode, SolutionPageError,
    SolutionPageNotice, WithdrawalCode,
};
pub use proposing_outcome::proposing_block_path;
pub use routes::{public_page_routes, routes, solution_routes};
