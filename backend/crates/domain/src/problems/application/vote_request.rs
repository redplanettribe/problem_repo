//! What casting and withdrawing a **Vote** share, on a **Problem**, a **Solution** or a
//! **Comment** (ADR 0027): the request, why one is refused, the checks run before storage is asked anything, and what
//! storage's answer means.

use time::OffsetDateTime;

use super::ports::Voting;
use crate::members::Member;
use crate::members::application::{MemberRepository, RepositoryError, may_write};

/// A **Member** pressing the pill of a **Problem**, a **Solution** or a **Comment**, to cast a
/// **Vote** or withdraw one.
#[derive(Debug, Clone, Copy)]
pub struct VoteRequest<'a> {
    /// The **Member** who votes, logged in.
    pub member: &'a Member,
    /// The version of the **Privacy notice** in force.
    pub consent_version: u32,
    /// The public number of what the pill is of: a post's among those of its kind (ADR 0018), or a
    /// **Comment's** (ADR 0029).
    pub number: i64,
}

/// Why a **Vote** was not cast or withdrawn. Nothing changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum VoteError {
    /// The **Member**'s consent is to an older **Privacy notice**, which they must accept
    /// again first (ADR 0014).
    #[error("the Member's consent is to an older Privacy notice")]
    ConsentNotCurrent,
    /// The **Member** is **Blocked** (ADR 0020).
    #[error("the Member is Blocked")]
    Blocked,
    /// Nothing anyone can see has the number, among the **Problems**, the **Solutions** or the
    /// **Comments** that were asked for, as when it is **Hidden**.
    #[error("nothing anyone can see has the number")]
    NotFound,
    /// The **Member** left the site while voting.
    #[error("the Member left the site")]
    NoMember,
    /// Storage failed.
    #[error(transparent)]
    Repository(#[from] RepositoryError),
}

/// Whether the **Member** of `request` may cast or withdraw a **Vote** at `now`: the checks
/// every use case runs before storage is asked anything about what the **Vote** is on.
pub(crate) async fn may_vote<M: MemberRepository>(
    members: &M,
    request: VoteRequest<'_>,
    now: OffsetDateTime,
) -> Result<(), VoteError> {
    let member = request.member;
    if !member.consent_is_current(request.consent_version) {
        return Err(VoteError::ConsentNotCurrent);
    }
    if !may_write(members, member.id(), now).await? {
        return Err(VoteError::Blocked);
    }
    Ok(())
}

/// What storage names the post by, when its answer says the **Vote** was cast or withdrawn, or why
/// nothing changed. A **Comment** is not named, so there it is nothing.
pub(crate) fn voted<P>(voting: Voting<P>) -> Result<P, VoteError> {
    match voting {
        Voting::Done(named) => Ok(named),
        Voting::NotFound => Err(VoteError::NotFound),
        Voting::NoMember => Err(VoteError::NoMember),
    }
}
