//! The Postgres adapter: the read queries and the read models they fill, where the Operator's
//! commands write, and where a **Member's** **Vote** is cast and withdrawn.
//!
//! Nothing here imports from `http`, the feature's or the shared one, and nothing here derives
//! `serde` or `utoipa` traits: how a Problem looks on the wire is `http`'s business.

mod problem_repository;
mod queries;
mod read_models;
mod vote_repository;

pub use problem_repository::PgProblemRepository;
pub use vote_repository::PgVoteRepository;

pub use queries::{
    ListOrder, SIMILAR_PROBLEMS_MAX, SIMILAR_PROBLEMS_THRESHOLD, by_number, categories,
    categories_of, count, count_posted_by_member, image_seen_by, images_of, list, posted_by_member,
    removals_since, removed, search, sitemap, tags_of,
};
pub use read_models::{
    CategoryReadModel, ProblemImageReadModel, ProblemReadModel, ProblemSearchReadModel,
    ProblemSitemapEntryReadModel,
};
