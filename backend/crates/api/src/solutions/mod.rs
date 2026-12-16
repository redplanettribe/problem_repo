//! **Solutions**: open-source projects that address one or more **Problems** (GLOSSARY.md).
//! Anyone reads them. A **Member** posts one for a **Problem** in two steps: the API asks the
//! **Repository's** host about it (ADR 0025) and keeps the answer, and the second step posts the
//! **Solution** with it, or says that the one the **Repository** already is addresses the
//! **Problem** too, which they may undo. Those routes, and the list of a **Problem's**
//! **Solutions**, sit under the Problems' in `app.rs`, since a **Solution** is proposed for one.
//! Its poster edits its text, and never its **Repository**, and removes it.
//!
//! The hosts are asked through the `domain` crate's `RepositoryHosts` port, one of whose
//! adapters `REPOSITORY_HOSTS` selects. The hourly cleanup's step here deletes the old checks
//! and the old log of statements, and lets the records of **Removed** **Solutions** forget their
//! posters.
//! The Members feature takes from here where a login on the way to proposing a **Solution**
//! lands, and one on the way to a **Solution's** own page, and the Problems feature how many
//! **Solutions** a **Problem** has.

mod cleanup;
mod http;
mod infrastructure;

pub use cleanup::clean_up;
pub use http::{proposing_block_path, routes, solution_number_path, solution_routes};
pub use infrastructure::{HostsAdapter, count_of_problem};
