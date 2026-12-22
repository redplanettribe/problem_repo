//! What casting and withdrawing a **Vote** share, on a post of either kind (ADR 0027): the
//! request, why one is refused, the checks run before storage is asked anything, and what
//! storage's answer means.

use time::OffsetDateTime;

use super::ports::Voting;
use crate::members::Member;
use crate::members::application::{MemberRepository, RepositoryError, may_write};

/// A **Member** pressing the pill of a **Problem** or a **Solution**, to cast a **Vote** or
/// withdraw one.
#[derive(Debug, Clone, Copy)]
pub struct VoteRequest<'a> {
    /// The **Member** who votes, logged in.
    pub member: &'a Member,
    /// The version of the **Privacy notice** in force.
    pub consent_version: u32,
    /// The public number of the post among those of its kind (ADR 0018).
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
    /// No post of the kind anyone can see has the number, as when it is **Hidden**.
    #[error("no post of the kind anyone can see has the number")]
    NoPost,
    /// The **Member** left the site while voting.
    #[error("the Member left the site")]
    NoMember,
    /// Storage failed.
    #[error(transparent)]
    Repository(#[from] RepositoryError),
}

/// Whether the **Member** of `request` may cast or withdraw a **Vote** at `now`: the checks
/// every use case runs before storage is asked anything about the post.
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

/// The post the **Vote** was about, when storage's answer says it was done, or why nothing
/// changed.
pub(crate) fn voted_post<P>(voting: Voting<P>) -> Result<P, VoteError> {
    match voting {
        Voting::Done(post) => Ok(post),
        Voting::NoPost => Err(VoteError::NoPost),
        Voting::NoMember => Err(VoteError::NoMember),
    }
}
