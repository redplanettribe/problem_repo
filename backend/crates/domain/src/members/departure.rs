use time::{Duration, OffsetDateTime};

use super::MemberId;

/// What becomes of the **Comments** of a **Member** who leaves the site: their choice, by the box
/// "Eliminar también mis comentarios" (ADR 0017).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommentsOnLeaving {
    /// They stay, posted by nobody, as what the Member posted does.
    Stay,
    /// Every one is **Removed**.
    Remove,
}

impl CommentsOnLeaving {
    /// The choice the box says when `removed` is whether it was ticked, or the record that keeps it.
    #[must_use]
    pub const fn removed_if(removed: bool) -> Self {
        if removed { Self::Remove } else { Self::Stay }
    }

    /// Whether they are **Removed**, as the record of the departure keeps it.
    #[must_use]
    pub const fn are_removed(self) -> bool {
        matches!(self, Self::Remove)
    }
}

/// The record that a **Member** left the site (ADR 0017).
///
/// It is what shows the leave was honoured, and it holds nothing about the person: an id that
/// no longer names anyone, what they chose for their **Comments**, and a time. The id is kept for
/// a while only so that a restored database backup can have the leave applied to it again, and the
/// choice so that it is applied as it was made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Departure {
    member_id: Option<MemberId>,
    comments: CommentsOnLeaving,
    departed_at: OffsetDateTime,
}

impl Departure {
    /// How long a departure keeps the id of the **Member** who left: the longest a database
    /// backup is kept, 7 days, plus a day. A backup older than that cannot be restored, so
    /// no leave is left to apply again; lengthening the retention means lengthening this.
    pub const MEMBER_ID_LIFETIME: Duration = Duration::days(8);

    /// How long a departure is kept: 5 years. Five calendar years hold at most two leap
    /// days, so counting both never deletes the record early.
    pub const LIFETIME: Duration = Duration::days(5 * 365 + 2);

    /// The record that the **Member** `member_id` left the site at `now`, with what they chose for
    /// their **Comments**.
    #[must_use]
    pub const fn record(
        member_id: MemberId,
        comments: CommentsOnLeaving,
        now: OffsetDateTime,
    ) -> Self {
        Self {
            member_id: Some(member_id),
            comments,
            departed_at: now,
        }
    }

    /// The same record once the id has been cleared from it.
    #[must_use]
    pub const fn without_member_id(self) -> Self {
        Self {
            member_id: None,
            comments: self.comments,
            departed_at: self.departed_at,
        }
    }

    /// The id the **Member** had, or `None` once it has been cleared.
    #[must_use]
    pub const fn member_id(&self) -> Option<MemberId> {
        self.member_id
    }

    /// What the **Member** chose for their **Comments**.
    #[must_use]
    pub const fn comments(&self) -> CommentsOnLeaving {
        self.comments
    }

    /// When the **Member** left.
    #[must_use]
    pub const fn departed_at(&self) -> OffsetDateTime {
        self.departed_at
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use time::{Date, Month};
    use uuid::Uuid;

    use super::*;

    const ANA: MemberId = MemberId::new(Uuid::from_u128(1));
    const NOW: OffsetDateTime = OffsetDateTime::UNIX_EPOCH;

    #[test]
    fn a_departure_records_who_left_when_and_what_they_chose_for_their_comments() {
        let departure = Departure::record(ANA, CommentsOnLeaving::Remove, NOW);

        assert_eq!(departure.member_id(), Some(ANA));
        assert_eq!(departure.comments(), CommentsOnLeaving::Remove);
        assert_eq!(departure.departed_at(), NOW);
    }

    #[test]
    fn a_departure_without_its_member_id_keeps_only_when_and_the_choice() {
        let departure = Departure::record(ANA, CommentsOnLeaving::Remove, NOW).without_member_id();

        assert_eq!(departure.member_id(), None);
        assert_eq!(departure.comments(), CommentsOnLeaving::Remove);
        assert_eq!(departure.departed_at(), NOW);
    }

    #[test]
    fn a_departure_is_kept_for_no_less_than_five_calendar_years() {
        // 2024 and 2028 are both leap years.
        let day = |year| Date::from_calendar_date(year, Month::February, 28).map(Date::midnight);
        let departed_at = day(2024).unwrap().assume_utc();
        let five_years_later = day(2029).unwrap().assume_utc();

        assert!(departed_at + Departure::LIFETIME >= five_years_later);
    }
}
