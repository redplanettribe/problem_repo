//! The adapters: those of the port a **Repository's** host is asked through, and the Postgres
//! ones, which keep the checks of **Repositories**, the **Solutions** and the **Votes** on them, with the read
//! queries.
//!
//! Nothing here imports from `http`, the feature's or the shared one, and nothing here derives
//! `serde` or `utoipa` traits.

mod allowance;
mod check_repository;
mod filing;
mod host_api;
mod hosts;
mod live_hosts;
mod queries;
mod read_models;
mod sample_hosts;
mod solution_repository;
mod storage;
mod vote_repository;

pub use check_repository::PgRepositoryCheckRepository;
pub use hosts::HostsAdapter;
pub use queries::{
    SIMILAR_SOLUTIONS_MAX, by_number, categories_holding_a_solution, count, count_of_each_problem,
    count_posted_by_member, filing_of, image_seen_by, latest_public_check, list, of_problem,
    on_cards, posted_by_member, proposed_solution, search, sitemap, visible_tag, votes_on,
};
pub use read_models::{
    CheckedRepositoryReadModel, ProposedSolutionReadModel, SolutionCardsReadModel,
    SolutionFilingReadModel, SolutionReadModel, SolutionSearchReadModel,
    SolutionSitemapEntryReadModel, SolutionVotesReadModel,
};
pub use solution_repository::PgSolutionRepository;
pub use vote_repository::PgSolutionVoteRepository;
