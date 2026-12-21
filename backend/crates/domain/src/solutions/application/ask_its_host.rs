//! Asking a **Repository's** host whether it is public, as the first step of proposing a
//! **Solution** does, whether or not it starts from a **Problem**.

use time::OffsetDateTime;
use uuid::Uuid;

use super::check_repository::CheckRefusal;
use super::ports::{
    CheckBeginning, HostAnswer, NewRepositoryCheck, PublicRepository, RepositoryCheckRepository,
    RepositoryHosts,
};
use crate::members::Member;
use crate::members::application::RepositoryError;
use crate::solutions::{REPOSITORY_CHECK_CAPS, RepositoryAddress};

/// The **Repository** a **Member** who may write gave the address of.
#[derive(Debug, Clone, Copy)]
pub(super) struct AskedRepository<'a> {
    /// The id the check gets if it is stored.
    pub id: Uuid,
    /// The **Member** who gave it.
    pub member: &'a Member,
    /// Its address as they typed it.
    pub repository: &'a str,
}

/// What became of asking.
#[derive(Debug)]
pub(super) enum Asked {
    /// It is public, and the answer is kept for the second step.
    Public(PublicRepository),
    /// It may not be proposed, by what was typed, the cap on checks or the host's answer.
    Refused(CheckRefusal),
    /// The **Member** left the site meanwhile.
    NoMember,
}

/// Asks, at `now`, the host of the **Repository** `asked` names for it, and keeps the answer (ADR
/// 0025): its address is on one of the three hosts, the **Member's** checks are not used up
/// ([`REPOSITORY_CHECK_CAPS`]), and the host answers that it is public.
///
/// The check is stored before its host is asked, so it counts whatever the host answers, and even
/// when nobody waits for the answer. One whose host was not asked after all is deleted again.
pub(super) async fn ask_its_host<C, H>(
    checks: &C,
    hosts: &H,
    asked: AskedRepository<'_>,
    now: OffsetDateTime,
) -> Result<Asked, RepositoryError>
where
    C: RepositoryCheckRepository,
    H: RepositoryHosts,
{
    let member = asked.member;
    let address = match RepositoryAddress::new(asked.repository) {
        Ok(address) => address,
        Err(invalid) => return Ok(Asked::Refused(CheckRefusal::Address(invalid))),
    };
    let check = NewRepositoryCheck {
        id: asked.id,
        member_id: member.id(),
        address,
        checked_at: now,
    };
    let caps = REPOSITORY_CHECK_CAPS.in_force(member.consented_at(), now);
    match checks.begin(&check, &caps).await? {
        CheckBeginning::Begun => {}
        CheckBeginning::CapReached(reached) => {
            return Ok(Asked::Refused(CheckRefusal::ChecksUsedUp(reached.wait())));
        }
        CheckBeginning::NoMember => return Ok(Asked::NoMember),
    }
    let repository = match hosts.ask(&check.address).await {
        HostAnswer::Public(repository) => repository,
        HostAnswer::NoPublicRepository => {
            return Ok(Asked::Refused(CheckRefusal::NoPublicRepository));
        }
        HostAnswer::CouldNotAnswer => {
            return Ok(Asked::Refused(CheckRefusal::HostCouldNotAnswer));
        }
        HostAnswer::NotAsked => {
            checks.delete_check(check.id).await?;
            return Ok(Asked::Refused(CheckRefusal::HostCouldNotAnswer));
        }
    };
    if checks.keep_answer(check.id, &repository).await? {
        Ok(Asked::Public(repository))
    } else {
        Ok(Asked::NoMember)
    }
}
