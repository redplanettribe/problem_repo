//! The use cases of the Problems feature and the ports they need.
//!
//! A use case is a function generic over its ports that is handed the current time, so it
//! knows nothing of cookies, HTTP or the clock.

mod allow_tag;
mod cast_vote;
mod clean_up_tags;
mod edit_problem;
#[cfg(test)]
pub(crate) mod fakes;
mod forget_old_posters;
mod hide_problem;
mod judged_tags;
mod merge_tag;
mod ports;
mod post_problem;
mod posting_state;
mod reapply_removals;
mod refuse_tag;
mod remove_problem;
mod remove_votes;
mod unhide_problem;
mod vote_request;
mod withdraw_vote;

pub use allow_tag::allow_tag;
pub use cast_vote::cast_vote;
pub use clean_up_tags::clean_up_tags;
pub use edit_problem::{EditProblemError, EditRequest, EditedProblem, ProblemEdited, edit_problem};
pub use forget_old_posters::forget_old_posters;
pub use hide_problem::{HideProblemError, hide_problem};
pub(crate) use judged_tags::judged_tags;
pub use merge_tag::{MergeTagError, merge_tag};
pub use ports::{
    CountedPosts, EarlierProblem, Editing, Posting, ProblemRepository, ProblemState,
    RemovedProblem, RemovedVotes, Removing, Revision, TagRepository, TaggedPosts, VoteRepository,
    VotedProblem, Voting,
};
pub use post_problem::{
    PostProblemError, PostedProblem, PostingRequest, ProblemPosted, post_problem,
};
pub use posting_state::{PostingState, posting_state};
pub use reapply_removals::reapply_removals;
pub use refuse_tag::refuse_tag;
pub use remove_problem::{ProblemRemoved, RemoveProblemError, remove_problem};
pub use remove_votes::{RemoveVotesError, remove_votes};
pub use unhide_problem::{UnhideProblemError, unhide_problem};
pub use vote_request::{VoteError, VoteRequest};
pub(crate) use vote_request::{may_vote, voted_post};
pub use withdraw_vote::withdraw_vote;
