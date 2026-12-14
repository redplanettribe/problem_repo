use time::{Duration, OffsetDateTime};

use super::posting_cap::{PostingCap, whole_units_rounded_up};
use super::tag::MAX_TAGS;

/// How many new **Tags** a **Member** may create in a rolling day (ADR 0026). Reusing a Tag
/// that exists is free.
pub const NEW_TAGS_PER_DAY: u32 = 20;

/// How long a creation of a **Tag** counts toward the cap, and so how long the log keeps it.
pub const TAG_CREATIONS_KEPT_FOR: Duration = Duration::days(1);

// A form of new Tags alone always fits a day with none created, so a wait always exists.
const _: () = assert!(MAX_TAGS <= NEW_TAGS_PER_DAY as usize);

/// The cap on new **Tags** for one **Member** at one moment (spec #311, "Creating a Tag, and
/// the cap"): [`NEW_TAGS_PER_DAY`] in a rolling day, counted from a log of the Tags they
/// created, as ADR 0019's caps are counted from the posts. A Tag created and taken off again,
/// or whose **Problem** was **Removed**, still counts: the log keeps no Tag, only when one was
/// created. There is no first-day number and no cap across the site.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NewTagCap {
    cap: PostingCap,
    now: OffsetDateTime,
}

impl NewTagCap {
    /// The cap for a form sent at `now`.
    #[must_use]
    pub const fn at(now: OffsetDateTime) -> Self {
        Self {
            cap: PostingCap::new(NEW_TAGS_PER_DAY, TAG_CREATIONS_KEPT_FOR),
            now,
        }
    }

    /// A **Tag** created at or before this moment no longer counts.
    #[must_use]
    pub fn counted_after(&self) -> OffsetDateTime {
        self.now - self.cap.window()
    }

    /// Whether `new` more **Tags** fit beside the ones the **Member** created at `created`.
    /// A form is judged whole: when its new Tags do not all fit, none is created.
    ///
    /// # Errors
    ///
    /// [`TagCapReached`] with the wait until they all fit.
    pub fn judge(&self, created: &[OffsetDateTime], new: usize) -> Result<(), TagCapReached> {
        // A form holds at most MAX_TAGS, so more than that is never asked.
        let new = u32::try_from(new.min(MAX_TAGS)).unwrap_or(u32::MAX);
        if new == 0 {
            return Ok(());
        }
        match self.cap.wait_for(created, self.now, new) {
            None => Ok(()),
            Some(wait) => Err(TagCapReached::after(wait)),
        }
    }
}

/// A form refused by the cap on new **Tags**, and how long until its new Tags fit. Nothing was
/// stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TagCapReached {
    hours: u32,
}

impl TagCapReached {
    fn after(wait: Duration) -> Self {
        Self {
            hours: whole_units_rounded_up(wait, Duration::HOUR).max(1),
        }
    }

    /// The wait, in whole hours rounded up, at least one: the copy says it in hours.
    #[must_use]
    pub const fn hours(&self) -> u32 {
        self.hours
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    const NOW: OffsetDateTime = OffsetDateTime::UNIX_EPOCH;

    fn cap() -> NewTagCap {
        NewTagCap::at(NOW)
    }

    /// `count` Tags created, the latest `latest_ago` before [`NOW`] and each `apart` before
    /// the next.
    fn created(count: u32, latest_ago: Duration, apart: Duration) -> Vec<OffsetDateTime> {
        (0..count).map(|n| NOW - latest_ago - apart * n).collect()
    }

    #[test]
    fn a_member_creates_20_new_tags_a_day() {
        assert_eq!(NEW_TAGS_PER_DAY, 20);
        assert_eq!(TAG_CREATIONS_KEPT_FOR, Duration::hours(24));
    }

    #[test]
    fn the_twentieth_new_tag_of_a_day_passes() {
        let created = created(19, Duration::hours(1), Duration::minutes(10));

        assert_eq!(cap().judge(&created, 1), Ok(()));
    }

    #[test]
    fn the_twenty_first_new_tag_of_a_day_is_refused_until_the_oldest_leaves_the_day() {
        let created = created(20, Duration::hours(1), Duration::minutes(30));

        // The oldest was created 1 hour + 19 * 30 minutes ago, 10 hours 30 minutes, so it
        // leaves the day in 13 hours 30 minutes: 14, rounded up.
        assert_eq!(cap().judge(&created, 1).unwrap_err().hours(), 14);
    }

    #[test]
    fn a_form_that_would_cross_the_cap_is_refused_whole() {
        let created = created(18, Duration::hours(1), Duration::ZERO);

        assert_eq!(cap().judge(&created, 2), Ok(()));
        assert!(cap().judge(&created, 3).is_err());
    }

    #[test]
    fn a_form_of_several_new_tags_waits_until_all_of_them_fit() {
        // 20 created, one an hour, the latest an hour ago.
        let created = created(20, Duration::hours(1), Duration::hours(1));

        // Three fit once the three oldest have left: the third oldest, created 18 hours ago,
        // leaves in 6 hours.
        assert_eq!(cap().judge(&created, 3).unwrap_err().hours(), 6);
    }

    #[test]
    fn a_form_with_no_new_tag_passes_at_the_cap() {
        let created = created(25, Duration::hours(1), Duration::ZERO);

        assert_eq!(cap().judge(&created, 0), Ok(()));
    }

    #[test]
    fn a_tag_stops_counting_exactly_a_day_after_it_was_created() {
        let mut created = created(19, Duration::hours(1), Duration::ZERO);
        created.push(NOW - Duration::days(1));

        assert_eq!(cap().judge(&created, 1), Ok(()));
        assert_eq!(cap().counted_after(), NOW - Duration::days(1));
    }

    #[test]
    fn a_wait_under_an_hour_is_an_hour() {
        let created = created(
            20,
            Duration::hours(23) + Duration::minutes(50),
            Duration::ZERO,
        );

        assert_eq!(cap().judge(&created, 1).unwrap_err().hours(), 1);
    }
}
