//! **Solutions**: open-source projects that address one or more **Problems** (GLOSSARY.md).
//! Anyone reads them. A **Member** posts one for a **Problem** in two steps: the API asks the
//! **Repository's** host about it (ADR 0025) and keeps the answer, and the second step posts the
//! **Solution** with it, or says that the one the **Repository** already is addresses the
//! **Problem** too, which they may undo. Those routes, and the list of a **Problem's**
//! **Solutions**, sit under the Problems' in `app.rs`, since a **Solution** is proposed for one;
//! and the list of those a **Member** posted sits under the **Member**, as their **Public page**
//! does. They may start from the **Repository** instead, with no **Problem**, and choose it in the
//! second step, or write a new one there, posted with it or not at all: the same check, rules and
//! caps, under the **Solutions'** own routes.
//! A **Member** gives one a **Vote** and withdraws it, by the rules of a **Problem's** (ADR 0027).
//! Its poster edits its text, its **Categories** and its **Tags**, and never its **Repository**, and removes it, and a
//! maintainer runs commands that hide one, show it again and remove it, and that stop one from
//! addressing a **Problem**; the **Operator** runs one that reapplies removals after a restore.
//!
//! The hosts are asked through the `domain` crate's `RepositoryHosts` port, one of whose
//! adapters `REPOSITORY_HOSTS` selects. The hourly cleanup's step here deletes the old checks
//! and the old log of statements, and lets the records of **Removed** **Solutions** forget their
//! posters.
//! The Members feature takes from here where a login on the way to proposing a **Solution**
//! lands, and one on the way to a **Solution's** own page or to its block that says it addresses
//! another **Problem**, and how many **Solutions** a **Member**
//! posted, which the Problems feature takes too, with how many a **Problem** has, and the outcome
//! codes of proposing a **Solution** and of undoing it, which the set of a **Problem's** page nests,
//! and those of a **Solution's** page, where a refused **Vote** leads.
//! The Reports feature takes the read that finds a **Solution** among those anyone may see, and
//! its address and the notices of its page. The Images feature takes them too, with that page's
//! refusals, for the pages its forms answer with, and
//! whether an **Image** hangs from a **Solution** the reader sees; a removal deletes a
//! **Solution's** **Images** with it. The commands of `operator` are what the binary's `backend solution` subcommands
//! call through the crate's root.

mod cleanup;
mod http;
mod infrastructure;
mod operator;

pub use cleanup::clean_up;
pub use http::{
    ProposingCode, SolutionEditPageError, SolutionFormCode, SolutionPageError, SolutionPageNotice,
    WithdrawalCode, addressing_block_path, proposing_block_path, public_page_routes, routes,
    solution_number_path, solution_path, solution_routes,
};
pub use infrastructure::{
    HostsAdapter, PgRepositoryCheckRepository, PgSolutionRepository, by_number,
    count_of_each_problem, count_posted_by_member, image_seen_by, visible_tag,
};
pub use operator::{
    AddressingToStop, ReapplySolutionRemovalsError, SolutionCommandError, SolutionToHide,
    SolutionToRemove, UnreadableSolutionCommand, hide_solution_by_number, list_solution_removals,
    reapply_solution_removals, remove_solution_by_number, solution_number_given,
    solution_removals_since, stop_addressing, unhide_solution_by_number,
};
