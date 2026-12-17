use time::OffsetDateTime;

use crate::members::MemberId;
use crate::problems::application::REPEAT_WINDOW;

/// That a **Solution** addresses a **Problem**, as a **Member** said it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AddressStatement {
    /// The **Member** who said it, or `None` once they left the site. Never shown.
    pub said_by: Option<MemberId>,
    /// When they said it.
    pub said_at: OffsetDateTime,
}

impl AddressStatement {
    /// Whether `member_id` saying it again at `now` is the same form sent twice: they said it
    /// themselves within the [`REPEAT_WINDOW`].
    pub(super) fn is_repeated_by(&self, member_id: MemberId, now: OffsetDateTime) -> bool {
        self.said_by == Some(member_id) && now - self.said_at < REPEAT_WINDOW
    }

    /// Whether `member_id` may withdraw it, when `standing` statements about its **Solution**
    /// are stored, itself and those about a **Hidden** **Problem** included.
    ///
    /// # Errors
    ///
    /// [`WithdrawalRefusal`], that it is not theirs before that it is the last.
    pub fn may_be_withdrawn_by(
        &self,
        member_id: MemberId,
        standing: i64,
    ) -> Result<(), WithdrawalRefusal> {
        if self.said_by != Some(member_id) {
            Err(WithdrawalRefusal::NotTheirs)
        } else if standing <= 1 {
            Err(WithdrawalRefusal::Last)
        } else {
            Ok(())
        }
    }
}

/// Why a statement that a **Solution** addresses a **Problem** is not withdrawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum WithdrawalRefusal {
    /// Another **Member** said it, or one who left the site.
    #[error("another Member said it")]
    NotTheirs,
    /// It is the **Solution's** last one.
    #[error("it is the Solution's last statement")]
    Last,
}

#[cfg(test)]
mod tests {
    use time::Duration;
    use uuid::Uuid;

    use super::*;

    const SAID: OffsetDateTime = OffsetDateTime::UNIX_EPOCH;

    fn ana() -> MemberId {
        MemberId::new(Uuid::from_u128(1))
    }

    fn beto() -> MemberId {
        MemberId::new(Uuid::from_u128(2))
    }

    fn said_by(said_by: Option<MemberId>) -> AddressStatement {
        AddressStatement {
            said_by,
            said_at: SAID,
        }
    }

    #[test]
    fn the_same_member_repeats_it_until_the_window_ends() {
        let statement = said_by(Some(ana()));
        let end = SAID + REPEAT_WINDOW;

        assert!(statement.is_repeated_by(ana(), SAID));
        assert!(statement.is_repeated_by(ana(), end - Duration::SECOND));
        assert!(!statement.is_repeated_by(ana(), end));
    }

    #[test]
    fn nobody_repeats_what_somebody_else_or_a_departed_member_said() {
        for statement in [said_by(Some(beto())), said_by(None)] {
            assert!(!statement.is_repeated_by(ana(), SAID));
        }
    }

    #[test]
    fn who_said_it_may_withdraw_it_unless_it_is_the_last() {
        let statement = said_by(Some(ana()));

        assert_eq!(statement.may_be_withdrawn_by(ana(), 2), Ok(()));
        assert_eq!(
            statement.may_be_withdrawn_by(ana(), 1),
            Err(WithdrawalRefusal::Last)
        );
    }

    #[test]
    fn nobody_withdraws_what_somebody_else_or_a_departed_member_said_even_the_last() {
        for statement in [said_by(Some(beto())), said_by(None)] {
            for standing in [2, 1] {
                assert_eq!(
                    statement.may_be_withdrawn_by(ana(), standing),
                    Err(WithdrawalRefusal::NotTheirs)
                );
            }
        }
    }
}
