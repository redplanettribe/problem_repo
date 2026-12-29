//! The Postgres adapter: the read queries and the read models they fill, where the Operator's
//! commands write, where a post of either kind is hidden and shown again and the records of
//! **Removed** ones forget their posters, those records, the pool of **Tags**, and where a
//! **Member's** **Vote** is cast and withdrawn.
//!
//! Nothing here imports from `http`, the feature's or the shared one, and nothing here derives
//! `serde` or `utoipa` traits: how a Problem looks on the wire is `http`'s business.

mod post_repository;
mod problem_repository;
mod queries;
mod read_models;
mod removal_records;
mod storage;
mod tag_repository;
mod tags_of_a_post;
mod vote_found;
mod vote_repository;

pub use post_repository::PgPostRepository;
pub use problem_repository::{
    NotPostable, PgProblemRepository, earlier_post, judge_new_problem, store_problem,
};
pub use removal_records::{
    listed_removal, removals_since, removed, removed_by, store_removal, stored_hiding,
};
pub use storage::{classify, delete_unused_tags};
pub use tag_repository::PgTagRepository;
pub use tags_of_a_post::claim_tags;
pub use vote_found::{VoteFound, cast_failed};
pub use vote_repository::PgVoteRepository;

pub use queries::{
    ListNarrowing, ListOrder, SIMILAR_PROBLEMS_MAX, SIMILAR_PROBLEMS_THRESHOLD, addressed_by,
    addressed_by_each, begin_search, by_number, categories, categories_holding_a_problem,
    categories_of, category_by_slug, count, count_posted_by_member, image_seen_by, list,
    lock_visible_problem, popular_tags, posted_by_member, search, sitemap, tags_of, titles_of,
    visible_tag, words_to_compare,
};
pub use read_models::{
    AddressedOnCardReadModel, AddressedProblemReadModel, CategoryReadModel, PostTitleReadModel,
    ProblemReadModel, ProblemSearchReadModel, ProblemSitemapEntryReadModel,
};
