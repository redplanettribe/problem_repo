//! The use cases of the Solutions feature and the ports they need.
//!
//! A use case is a function generic over its ports that is handed the current time, so it
//! knows nothing of cookies, HTTP or the clock.

mod check_repository;
#[cfg(test)]
mod fakes;
mod forget_old_checks;
mod ports;

pub use check_repository::{
    CheckRefusal, CheckRepositoryError, CheckRequest, CheckedRepository, check_repository,
};
pub use forget_old_checks::forget_old_checks;
pub use ports::{
    AddressedProblem, CheckBeginning, HostAnswer, NewRepositoryCheck, PublicRepository,
    RepositoryCheckRepository, RepositoryHosts,
};
