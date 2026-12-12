use super::ports::{MemberRepository, RepositoryError};
use crate::members::EmailAddress;

/// Why the **Login** of someone who left the site was not unblocked. Nothing changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum UnblockLoginError {
    /// The block list holds no entry for the address: nobody left the site while **Blocked**
    /// with it as their **Login**, or the entry lapsed and was deleted, or they came back.
    #[error("the block list holds no entry for that address")]
    NotListed,
    /// Storage failed.
    #[error(transparent)]
    Repository(#[from] RepositoryError),
}

/// A maintainer lifts the block of someone who left the site while **Blocked**, by the
/// address of their email **Login**, so a mistake can be undone once there is no **Username**
/// to name them by (spec #202): its entry leaves the block list, and if they come back through
/// it they are not Blocked.
///
/// # Errors
///
/// [`UnblockLoginError`]: the block list holds no entry for `address`, or storage failed.
pub async fn unblock_login<M: MemberRepository>(
    members: &M,
    address: &EmailAddress,
) -> Result<(), UnblockLoginError> {
    if members.unlist_block(address).await? {
        Ok(())
    } else {
        Err(UnblockLoginError::NotListed)
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use pollster::block_on;

    use super::super::fakes::{InMemoryMembers, NOW, address};
    use super::*;
    use crate::members::Block;
    use crate::reports::ReportReason;

    fn block() -> Block {
        Block::new(ReportReason::SpamOrAdvertising, None, NOW).unwrap()
    }

    #[test]
    fn unblocking_takes_that_address_alone_off_the_block_list() {
        let members = InMemoryMembers::default()
            .with_listed_block(&address("ana"), block())
            .with_listed_block(&address("beto"), block());

        let unblocked = block_on(unblock_login(&members, &address("ana")));

        assert_eq!(unblocked, Ok(()));
        assert_eq!(members.listed_blocks(), [(address("beto"), block())]);
    }

    #[test]
    fn unblocking_an_address_the_block_list_does_not_hold_says_so() {
        let members = InMemoryMembers::default().with_listed_block(&address("beto"), block());

        let unblocked = block_on(unblock_login(&members, &address("ana")));

        assert_eq!(unblocked, Err(UnblockLoginError::NotListed));
        assert_eq!(members.listed_blocks(), [(address("beto"), block())]);
    }

    #[test]
    fn an_entry_that_cannot_be_taken_off_is_an_error() {
        let members = InMemoryMembers::default().with_listed_block(&address("ana"), block());
        members.fail();

        let unblocked = block_on(unblock_login(&members, &address("ana")));

        assert_eq!(
            unblocked,
            Err(UnblockLoginError::Repository(RepositoryError))
        );
    }
}
