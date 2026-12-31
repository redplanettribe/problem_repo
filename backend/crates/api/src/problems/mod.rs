//! **Problems**: concrete needs someone in the community has (GLOSSARY.md). Anyone reads them. A
//! **Member** writes by posting one, giving it a **Vote** and withdrawing it, and editing or
//! removing what they posted, an edit changing how it is filed under **Categories** and its
//! **Tags** too. A maintainer runs commands that hide a Problem, or a **Solution**, and show it
//! again, that remove a Problem, and that refuse, allow and merge a Tag; the **Operator** runs one
//! that reapplies removals after a restore. The hourly cleanup lets the records of **Removed**
//! Problems forget their posters, the log of Tags created forget what is more than a day old, and
//! deletes every Tag no post carries. Each write copies the shape of `members/`: a use case of the
//! `domain` crate with an adapter from `infrastructure`.
//!
//! The reference shape for a feature's reads: `infrastructure` talks to Postgres and `http` talks HTTP.
//! Each owns its representation, and the only place they meet is a `From` in `http`. Reads skip
//! the domain on purpose: listing protects no invariant, so no use case or entity sits here.
//!
//! What it re-exports beside its routes is for a feature that hangs from a **Problem**, as a
//! **Report** does: how a request names one, the read that finds it among those anyone may see,
//! the lock that keeps one visible while a **Solution** is posted for it, those a **Solution**
//! addresses and what its card says of them, how many a **Member** posted, for the rest of their
//! **Public page**, whether an **Image** hangs from one the reader sees, its address on the site,
//! and the outcome codes of its page, where the forms about its **Images**, its **Reports** and
//! its **Solutions** lead, and of its edit page, where a **Blocked** **Member** who sends an
//! **Image** is led, that of a refused **Vote** and that of an edit of a **Hidden** post, which a
//! **Solution's** page receives too, and the notices of the home page, where joining, leaving the
//! site and removing a **Solution** lead too; the codes of a refusal by a posting cap, or by a
//! rule of the **Categories** or the **Tags**, the rows of the Tags a post of either kind carries,
//! created and deleted, how a new **Problem** is judged, stored and logged, which one posted with
//! a **Solution** is too, and the record of a **Removed** post, which a **Solution** shares, with
//! the list the **Operator** saves of them, which the **Comments** share too, as its search shares the words a search takes, its
//! time limit, what it compares when nothing matches and how similar that must be, its list the
//! **Category** one is narrowed by, and its **Votes** what reads the pill, answers it and says
//! what a statement about a **Vote** found; the two actions of a pill, cast and withdraw, which
//! the **Votes** on **Solutions** and on **Comments** share; `PgPostRepository`, by which the
//! Solutions feature reads whether a **Solution** is there, **Hidden** or not, and its cleanup has
//! the records of **Removed** ones forget their posters; and `PgVoteRepository`, for the
//! Members feature's command that removes a **Blocked** **Member's** Votes. The rest is for code
//! outside the crate's routes to call: its part of the hourly cleanup; the commands of `operator`
//! and `tag_operator`, and those of `post_operator`, which hide a post of either kind and show it
//! again, which the binary's `backend problem`, `backend tag` and `backend solution` subcommands
//! call through the crate's root; and `PgProblemRepository` and, again, `PgVoteRepository`, for
//! the tests that arrange a **Problem** and a **Vote**.

mod cleanup;
mod http;
mod infrastructure;
mod operator;
mod post_operator;
mod removal_list;
mod tag_operator;

pub use cleanup::clean_up;
pub use http::{
    CategoriesCode, CategoryResponse, HiddenPostCode, HomePageNotice, ListOrderParams, Narrowed,
    PillPressed, PostingCapCode, PostingStateResponse, ProblemEditPageError, ProblemFormCode,
    ProblemNoticeCode, ProblemPageError, ProblemPageNotice, SearchParams, TagsCode, VoteAction,
    VoteCode, VoteForm, duplicate_in_query, log_posting_cap, log_problem_posted, post_number,
    post_number_path, post_path, problem_number_path, problem_path, public_page_routes, routes,
    tag_in_query, tag_wait_in_query,
};
pub use infrastructure::{
    AddressedOnCardReadModel, AddressedProblemReadModel, CategoryReadModel, ListNarrowing,
    ListOrder, NotPostable, PgPostRepository, PgProblemRepository, PgTagRepository,
    PgVoteRepository, PostTitleReadModel, SIMILAR_PROBLEMS_MAX, SIMILAR_PROBLEMS_THRESHOLD,
    VoteFound, addressed_by, addressed_by_each, begin_search, by_number, cast_failed, categories,
    claim_tags, classify, count_posted_by_member, delete_unused_tags, earlier_post, image_seen_by,
    judge_new_problem, listed_removal, lock_visible_problem, removals_since, removed, removed_by,
    store_problem, store_removal, stored_hiding, titles_of, words_to_compare,
};
pub use operator::{
    ListRemovalsError, ProblemCommandError, ProblemToRemove, ReapplyRemovalsError,
    RemovalsReapplied, UnreadableProblemCommand, list_removals, problem_removals_since,
    reapply_removals, remove_problem_by_number,
};
pub use post_operator::{
    PostCommandError, PostToHide, UnreadablePostCommand, hide_post_by_number, post_number_given,
    unhide_post_by_number,
};
pub use removal_list::{RemovalsOf, UnreadableRemoval, read_removals, write_removals};
pub use tag_operator::{
    NotATag, TagCommandError, TagToMerge, allow_tag_by_name, merge_tag_by_name, refuse_tag_by_name,
    tag_given,
};
