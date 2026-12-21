//! The use cases of the Solutions feature and the ports they need.
//!
//! A use case is a function generic over its ports that is handed the current time, so it
//! knows nothing of cookies, HTTP or the clock.

mod addressing_state;
mod ask_its_host;
mod caps;
mod cast_vote;
mod check_repository;
mod check_standalone_repository;
mod edit_solution;
#[cfg(test)]
mod fakes;
mod forget_old_checks;
mod forget_old_posters;
mod forget_old_statements;
mod hide_solution;
mod ports;
mod post_solution;
mod post_solution_with_new_problem;
mod proposing_state;
mod reapply_removals;
mod remove_solution;
mod say_it_addresses;
mod solution_form;
mod solution_posting_state;
mod stop_addressing;
mod unhide_solution;
mod withdraw_statement;
mod withdraw_vote;

pub use addressing_state::addressing_state;
pub use cast_vote::cast_vote;
pub use check_repository::{
    CheckRefusal, CheckRepositoryError, CheckRequest, CheckedRepository, check_repository,
};
pub use check_standalone_repository::{
    StandaloneCheck, StandaloneCheckError, StandaloneCheckRequest, check_standalone_repository,
};
pub use edit_solution::{
    EditSolutionError, EditSolutionRequest, EditedSolution, SolutionEdited, edit_solution,
};
pub use forget_old_checks::forget_old_checks;
pub use forget_old_posters::forget_old_posters;
pub use forget_old_statements::forget_old_statements;
pub use hide_solution::{HideSolutionError, hide_solution};
pub use ports::{
    Addressing, CheckBeginning, ExistingSolution, HostAnswer, NamedSolution, NewAddressStatement,
    NewRepositoryCheck, NewSolution, PostingWithNewProblem, ProposalProblem, PublicCheck,
    PublicRepository, RemovedSolution, RepositoryCheckRepository, RepositoryHosts, SolutionContent,
    SolutionEditing, SolutionPosting, SolutionRemoving, SolutionRepository, SolutionState,
    SolutionVoteRepository, Withdrawal,
};
pub use post_solution::{
    PostSolutionError, PostSolutionRequest, SolutionPosted, SolutionRefusal, post_solution,
};
pub use post_solution_with_new_problem::{
    NewProblemRefusal, PostWithNewProblemError, PostWithNewProblemRequest, PostedWithNewProblem,
    TypedProblem, post_solution_with_new_problem,
};
pub use proposing_state::{ProposingCap, ProposingState, proposing_state};
pub use reapply_removals::reapply_removals;
pub use remove_solution::{RemoveSolutionError, SolutionRemoved, remove_solution};
pub use say_it_addresses::{
    SayItAddressesError, SayItAddressesRequest, StatementMade, StatementRefusal, say_it_addresses,
};
pub use solution_form::SolutionFormError;
pub use solution_posting_state::{SolutionPostingState, solution_posting_state};
pub use stop_addressing::{StopAddressingError, stop_addressing};
pub use unhide_solution::{UnhideSolutionError, unhide_solution};
pub use withdraw_statement::{
    WithdrawStatementError, WithdrawStatementRequest, withdraw_statement,
};
pub use withdraw_vote::withdraw_vote;
