use time::{Duration, OffsetDateTime};

use crate::reports::ReportReason;

/// A rule of the **Block** that was broken. Nothing was blocked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum BlockError {
    /// The date the block was to last until is not after now, so it would lapse at once.
    #[error("a block must last until a later moment")]
    UntilHasPassed,
}

/// What a maintainer records on a **Login** to stop its **Member** from writing (ADR 0020):
/// the reason, one of the four a **Report** gives, and the moment the block lapses, its
/// review date. It carries no note, so that nothing written about a person is kept
/// (spec #202).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Block {
    reason: ReportReason,
    until: OffsetDateTime,
}

impl Block {
    /// A block made at `now` for `reason`, lasting until `until`, or for a year when the
    /// maintainer gives no date. Blocking again makes a new one, which replaces the old, so
    /// renewing is blocking again.
    ///
    /// # Errors
    ///
    /// [`BlockError::UntilHasPassed`] when `until` is not after `now`.
    pub fn new(
        reason: ReportReason,
        until: Option<OffsetDateTime>,
        now: OffsetDateTime,
    ) -> Result<Self, BlockError> {
        let until = until.unwrap_or_else(|| Self::a_year_after(now));
        if until <= now {
            return Err(BlockError::UntilHasPassed);
        }
        Ok(Self { reason, until })
    }

    /// Rebuilds a **Block** an adapter read from storage, without applying any rule.
    #[must_use]
    pub const fn from_storage(reason: ReportReason, until: OffsetDateTime) -> Self {
        Self { reason, until }
    }

    /// The moment a calendar year after `now`, when a block made at `now` with no date
    /// lapses. On the 29th of February it is the 28th of the year after, so a block never
    /// lasts longer than a year by default.
    #[must_use]
    pub fn a_year_after(now: OffsetDateTime) -> OffsetDateTime {
        now.replace_year(now.year() + 1).unwrap_or_else(|_| {
            (now - Duration::DAY)
                .replace_year(now.year() + 1)
                .unwrap_or(now + Duration::days(365))
        })
    }

    /// Why the **Member** was blocked.
    #[must_use]
    pub const fn reason(&self) -> ReportReason {
        self.reason
    }

    /// The moment the block lapses.
    #[must_use]
    pub const fn until(&self) -> OffsetDateTime {
        self.until
    }

    /// Whether the block still stops its **Member** at `now`: it lapses exactly at
    /// [`Self::until`], whether or not the hourly cleanup has lifted it yet.
    #[must_use]
    pub fn is_in_force_at(&self, now: OffsetDateTime) -> bool {
        now < self.until
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use time::{Date, Month, Time};

    use super::*;

    /// The moment `hour`:30 UTC on that day.
    fn at(year: i32, month: Month, day: u8, hour: u8) -> OffsetDateTime {
        let date = Date::from_calendar_date(year, month, day).unwrap();
        date.with_time(Time::from_hms(hour, 30, 0).unwrap())
            .assume_utc()
    }

    fn now() -> OffsetDateTime {
        at(2026, Month::December, 12, 15)
    }

    #[test]
    fn a_block_with_no_date_lasts_a_calendar_year() {
        let block = Block::new(ReportReason::SpamOrAdvertising, None, now()).unwrap();

        assert_eq!(block.reason(), ReportReason::SpamOrAdvertising);
        assert_eq!(block.until(), at(2027, Month::December, 12, 15));
    }

    #[test]
    fn a_block_made_on_the_29th_of_february_lapses_on_the_28th_a_year_later() {
        let leap_day = at(2028, Month::February, 29, 9);

        let block = Block::new(ReportReason::Other, None, leap_day).unwrap();

        assert_eq!(block.until(), at(2029, Month::February, 28, 9));
    }

    #[test]
    fn a_block_lasts_until_the_date_given() {
        let until = at(2027, Month::March, 1, 0);

        let block = Block::new(ReportReason::PersonalData, Some(until), now()).unwrap();

        assert_eq!(block.until(), until);
    }

    #[test]
    fn a_block_may_be_given_a_date_more_than_a_year_away() {
        let until = at(2030, Month::January, 1, 0);

        let block = Block::new(ReportReason::OffensiveOrIllegal, Some(until), now()).unwrap();

        assert_eq!(block.until(), until);
    }

    #[test]
    fn a_block_cannot_last_until_a_moment_that_has_come() {
        for until in [
            now(),
            now() - Duration::SECOND,
            at(2026, Month::January, 1, 0),
        ] {
            let block = Block::new(ReportReason::Other, Some(until), now());

            assert_eq!(block, Err(BlockError::UntilHasPassed), "{until}");
        }
    }

    #[test]
    fn a_block_is_in_force_until_the_moment_it_lapses_and_not_from_then_on() {
        let block = Block::new(ReportReason::SpamOrAdvertising, None, now()).unwrap();
        let until = block.until();

        assert!(block.is_in_force_at(now()));
        assert!(block.is_in_force_at(until - Duration::SECOND));
        assert!(!block.is_in_force_at(until));
        assert!(!block.is_in_force_at(until + Duration::DAY));
    }
}
