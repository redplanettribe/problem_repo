//! **Solutions**: open-source projects that address one or more **Problems** (GLOSSARY.md).
//! So far a **Member** takes the first step of proposing one for a **Problem**: the API asks the
//! **Repository's** host about it (ADR 0025), keeps the answer, and reads it back for the second
//! step. The routes sit under the Problems' in `app.rs`, since a **Solution** is proposed for
//! one.
//!
//! The hosts are asked through the `domain` crate's `RepositoryHosts` port, one of whose
//! adapters `REPOSITORY_HOSTS` selects. The hourly cleanup's step here deletes the old checks.
//! The Members feature takes from here where a login on the way to proposing a **Solution**
//! lands.

mod cleanup;
mod http;
mod infrastructure;

pub use cleanup::clean_up;
pub use http::{proposing_block_path, routes};
pub use infrastructure::HostsAdapter;
