//! The use cases of the Solutions feature and the ports they need.
//!
//! A use case is a function generic over its ports that is handed the current time, so it
//! knows nothing of cookies, HTTP or the clock.

mod check_repository;
#[cfg(test)]
mod fakes;
mod forget_old_checks;
mod ports;
mod post_solution;
mod proposing_state;

pub use check_repository::{
    CheckRefusal, CheckRepositoryError, CheckRequest, CheckedRepository, check_repository,
};
pub use forget_old_checks::forget_old_checks;
pub use ports::{
    AddressStatement, CheckBeginning, ExistingSolution, HostAnswer, NewRepositoryCheck,
    NewSolution, ProposalProblem, PublicCheck, PublicRepository, RepositoryCheckRepository,
    RepositoryHosts, SolutionPosting, SolutionRepository,
};
pub use post_solution::{
    PostSolutionError, PostSolutionRequest, SolutionPosted, SolutionRefusal, post_solution,
};
pub use proposing_state::{ProposingState, proposing_state};
