//! **Solutions**: open-source projects that address one or more **Problems** (GLOSSARY.md).

mod repository_address;
mod solution;
mod where_to_use;

pub use repository_address::{InvalidRepositoryAddress, RepositoryAddress, RepositoryHost};
pub use solution::{SolutionError, SolutionText};
pub use where_to_use::{WhereToUse, WhereToUseError};
