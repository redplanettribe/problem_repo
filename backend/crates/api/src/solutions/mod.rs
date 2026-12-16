//! **Solutions**: open-source projects that address one or more **Problems** (GLOSSARY.md).
//! So far it holds the adapters of the `domain` crate's `RepositoryHosts` port, which asks a
//! **Repository's** host about it (ADR 0025), one of which `REPOSITORY_HOSTS` selects.

mod infrastructure;

pub use infrastructure::HostsAdapter;
