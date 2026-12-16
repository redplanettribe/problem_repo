use time::OffsetDateTime;
use uuid::Uuid;

use crate::members::MemberId;
use crate::members::application::RepositoryError;
use crate::problems::{CapReached, CapsInForce};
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

/// The **Problem** a **Member** proposes a **Solution** for, as far as its address on the site
/// needs it (ADR 0018).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProposalProblem {
    /// Its public number.
    pub number: i64,
    /// Its title, which the slug of its address is derived from.
    pub title: String,
}

/// A check of a **Repository** a **Member** asks for, before its host is asked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewRepositoryCheck {
    /// The id its row gets.
    pub id: Uuid,
    /// The **Member** who asks for it, the only one its answer serves.
    pub member_id: MemberId,
    /// Where the **Repository** is, read from what the **Member** typed.
    pub address: RepositoryAddress,
    /// When it was asked for.
    pub checked_at: OffsetDateTime,
}

/// What became of beginning a check.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckBeginning {
    /// It is stored and counted, so its host may be asked.
    Begun,
    /// The **Member's** checks are used up. Nothing is stored.
    CapReached(CapReached),
    /// The **Member** left the site. Nothing is stored.
    NoMember,
}

/// Where the checks of **Repositories** are kept, each with the **Member** it answered, beside
/// the **Problems** a **Solution** may be proposed for (spec #333, "The Repository check").
#[expect(
    async_fn_in_trait,
    reason = "use cases are generic over the port, so the future's Send bound is resolved at each call site"
)]
pub trait RepositoryCheckRepository {
    /// The **Problem** numbered `number`, if anyone can see it: a **Hidden** one is none, even
    /// to its poster.
    async fn visible_problem(
        &self,
        number: i64,
    ) -> Result<Option<ProposalProblem>, RepositoryError>;

    /// Stores `check` with no answer yet, unless `caps` refuse one more beside the checks of
    /// the same **Member** stored after [`CapsInForce::counted_after`]. Counting and storing
    /// are one step, so two checks at once cannot both take the last place.
    async fn begin(
        &self,
        check: &NewRepositoryCheck,
        caps: &CapsInForce,
    ) -> Result<CheckBeginning, RepositoryError>;

    /// Keeps what the host answered to the check `check_id`, that `repository` is public, and
    /// answers whether the check is still stored: it goes with its **Member**.
    async fn keep_answer(
        &self,
        check_id: Uuid,
        repository: &PublicRepository,
    ) -> Result<bool, RepositoryError>;

    /// Deletes every check asked for at or before `checked_at_or_before`.
    async fn delete_checks(
        &self,
        checked_at_or_before: OffsetDateTime,
    ) -> Result<(), RepositoryError>;
}
