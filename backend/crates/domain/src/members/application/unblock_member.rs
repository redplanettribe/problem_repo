use super::ports::{MemberRepository, RepositoryError};
use crate::members::MemberId;

/// Why a **Member** was not unblocked. Nothing changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum UnblockMemberError {
    /// None of the **Member's** **Logins** is **Blocked**.
    #[error("the Member is not Blocked")]
    NotBlocked,
    /// Storage failed.
    #[error(transparent)]
    Repository(#[from] RepositoryError),
}

/// A maintainer lifts the block of the **Member** `member_id`, so a mistake can be undone
/// (spec #202): every **Login** of theirs is cleared of it, and they may write again.
///
/// # Errors
///
/// [`UnblockMemberError`]: none of their **Logins** is **Blocked**, or storage failed.
pub async fn unblock_member<M: MemberRepository>(
    members: &M,
    member_id: MemberId,
) -> Result<(), UnblockMemberError> {
    if members.unblock(member_id).await? {
        Ok(())
    } else {
        Err(UnblockMemberError::NotBlocked)
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use pollster::block_on;

    use super::super::fakes::{InMemoryMembers, NOW, address, member};
    use super::*;
    use crate::members::Block;
    use crate::reports::ReportReason;

    fn block() -> Block {
        Block::new(ReportReason::SpamOrAdvertising, None, NOW).unwrap()
    }

    #[test]
    fn unblocking_clears_the_block_of_every_login_of_that_member_alone() {
        let members = InMemoryMembers::default()
            .with_login(&address("ana"), &member(1, "ana"))
            .with_login(&address("ana.otra"), &member(1, "ana"))
            .with_login(&address("beto"), &member(2, "beto"))
            .with_block(&address("ana"), block())
            .with_block(&address("ana.otra"), block())
            .with_block(&address("beto"), block());

        let unblocked = block_on(unblock_member(&members, member(1, "ana").id()));

        assert_eq!(unblocked, Ok(()));
        assert_eq!(members.blocks_by_login(), [(address("beto"), block())]);
    }

    #[test]
    fn unblocking_a_member_who_is_not_blocked_says_so() {
        let members = InMemoryMembers::default().with_login(&address("ana"), &member(1, "ana"));

        let unblocked = block_on(unblock_member(&members, member(1, "ana").id()));

        assert_eq!(unblocked, Err(UnblockMemberError::NotBlocked));
    }

    #[test]
    fn a_block_that_cannot_be_lifted_is_an_error() {
        let members = InMemoryMembers::default()
            .with_login(&address("ana"), &member(1, "ana"))
            .with_block(&address("ana"), block());
        members.fail();

        let unblocked = block_on(unblock_member(&members, member(1, "ana").id()));

        assert_eq!(
            unblocked,
            Err(UnblockMemberError::Repository(RepositoryError))
        );
    }
}
