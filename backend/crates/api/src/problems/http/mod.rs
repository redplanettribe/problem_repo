//! The HTTP adapter: the handlers, the request and response DTOs, a Problem's address on the
//! site, how the number of a post of either kind is written, and where the browser is sent after
//! posting a Problem, editing one, voting for one or removing one.
//!
//! This layer calls `infrastructure`'s read queries and maps their read models with `From`, and
//! hands a post, an edit, a **Vote** or a removal to its use case with `infrastructure`'s
//! adapters; nothing flows the other way. `responses` stays private to this module, so `infrastructure`
//! cannot name a DTO: the compiler keeps that direction. The list of **Solutions** looks up what
//! narrows it with `Narrowed`, and names the **Category** with `CategoryResponse`; a **Vote** on a
//! **Solution** is read and answered with what `voting` and `vote_outcome` hold.

mod address;
mod edit_outcome;
mod narrowed;
mod outcome_codes;
mod posting_outcome;
mod removal_outcome;
mod requests;
mod responses;
mod routes;
mod vote_outcome;
mod voting;

pub use address::{post_number, post_number_path, post_path, problem_number_path, problem_path};
pub use narrowed::Narrowed;
pub use outcome_codes::{
    CategoriesCode, HiddenPostCode, HomePageNotice, PostingCapCode, ProblemEditPageError,
    ProblemFormCode, ProblemNoticeCode, ProblemPageError, ProblemPageNotice, TagsCode, VoteCode,
};
pub use posting_outcome::{duplicate_in_query, tag_in_query, tag_wait_in_query};
pub use requests::{ListOrderParams, SearchParams, VoteForm};
pub use responses::{CategoryResponse, PostingStateResponse};
pub use routes::{log_posting_cap, log_problem_posted, public_page_routes, routes};
pub use voting::{PillPressed, VoteAction};
