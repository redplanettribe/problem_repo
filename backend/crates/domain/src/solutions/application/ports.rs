use crate::solutions::{RepositoryAddress, RepositoryHost};

/// A public **Repository**, as its host describes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PublicRepository {
    /// The host it is on.
    pub host: RepositoryHost,
    /// The host's numeric id for it. With the host it is the **Repository's** identity, since
    /// nothing else survives a rename (ADR 0025).
    pub host_repository_id: i64,
    /// Its canonical path: the one it has now, in the host's own capitals, whatever the path it
    /// was asked for by.
    pub path: String,
    /// The SPDX id of the licence the host detects, if it detects one.
    pub licence: Option<String>,
}

/// What became of asking a host for a **Repository**.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HostAnswer {
    /// The **Repository** is public.
    Public(PublicRepository),
    /// There is no public **Repository** there. A missing one and a private one are alike,
    /// since a host does not tell them apart to a stranger.
    NoPublicRepository,
    /// The host could not answer, which says nothing of the **Repository**.
    CouldNotAnswer,
}

/// The hosts **Repositories** are on, each asked for what it knows of one (ADR 0025).
#[expect(
    async_fn_in_trait,
    reason = "use cases are generic over the port, so the future's Send bound is resolved at each call site"
)]
pub trait RepositoryHosts {
    /// Asks the host of `address` for the **Repository** there. A renamed one answers under its
    /// old path too, with the path it has now.
    async fn ask(&self, address: &RepositoryAddress) -> HostAnswer;
}
