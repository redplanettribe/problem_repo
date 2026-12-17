//! **Solutions**: open-source projects that address one or more **Problems** (GLOSSARY.md).

mod address_statement;
pub mod application;
mod limits;
mod repository_address;
mod solution;
mod where_to_use;

pub use address_statement::{AddressStatement, WithdrawalRefusal};
pub use limits::{
    ADDRESS_STATEMENT_CAPS, CHECK_USABLE_FOR, CHECKS_KEPT_FOR, REPOSITORY_CHECK_CAPS,
    STATEMENTS_LOGGED_FOR,
};
pub use repository_address::{InvalidRepositoryAddress, RepositoryAddress, RepositoryHost};
pub use solution::{SolutionError, SolutionText};
pub use where_to_use::{WhereToUse, WhereToUseError};
