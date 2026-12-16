//! The use cases of the Solutions feature and the ports they need.
//!
//! A use case is a function generic over its ports that is handed the current time, so it
//! knows nothing of cookies, HTTP or the clock.

mod caps;
mod check_repository;
mod edit_solution;
#[cfg(test)]
mod fakes;
mod forget_old_checks;
mod forget_old_statements;
mod ports;
mod post_solution;
mod proposing_state;
mod say_it_addresses;
mod withdraw_statement;

pub use check_repository::{
    CheckRefusal, CheckRepositoryError, CheckRequest, CheckedRepository, check_repository,
};
pub use edit_solution::{
    EditSolutionError, EditSolutionRequest, EditedSolution, SolutionEdited, edit_solution,
};
pub use forget_old_checks::forget_old_checks;
pub use forget_old_statements::forget_old_statements;
pub use ports::{
    AddressStatement, Addressing, CheckBeginning, ExistingSolution, HostAnswer,
    NewAddressStatement, NewRepositoryCheck, NewSolution, ProposalProblem, PublicCheck,
    PublicRepository, RepositoryCheckRepository, RepositoryHosts, SolutionEditing, SolutionPosting,
    SolutionRepository, Withdrawal, WithdrawalRefusal,
};
pub use post_solution::{
    PostSolutionError, PostSolutionRequest, SolutionPosted, SolutionRefusal, post_solution,
};
pub use proposing_state::{ProposingCap, ProposingState, proposing_state};
pub use say_it_addresses::{
    SayItAddressesError, SayItAddressesRequest, StatementMade, StatementRefusal, say_it_addresses,
};
pub use withdraw_statement::{
    WithdrawStatementError, WithdrawStatementRequest, withdraw_statement,
};
