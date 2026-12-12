//! The use cases of the Problems feature and the ports they need.
//!
//! A use case is a function generic over its ports that is handed the current time, so it
//! knows nothing of cookies, HTTP or the clock.

#[cfg(test)]
mod fakes;
mod hide_problem;
mod ports;
mod post_problem;
mod posting_state;
mod unhide_problem;

pub use hide_problem::{HideProblemError, hide_problem};
pub use ports::{CountedPosts, EarlierProblem, Posting, ProblemRepository, ProblemState};
pub use post_problem::{
    PostProblemError, PostedProblem, PostingRequest, ProblemPosted, REPEAT_WINDOW, post_problem,
};
pub use posting_state::{PostingState, posting_state};
pub use unhide_problem::{UnhideProblemError, unhide_problem};
