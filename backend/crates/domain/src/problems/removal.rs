use time::{Duration, OffsetDateTime};

use crate::members::MemberId;
use crate::problems::Hiding;
use crate::reports::ReportReason;

/// How long after a **Problem** was posted the record of its removal names its poster: the
/// longest window a posting cap looks back, so a **Removed** Problem counts toward its poster's
/// caps exactly as long as a cap can read it (spec #249, ADR 0022). A Problem posted longer
/// ago than this when it is removed is recorded with no poster at all.
pub const POSTER_KEPT_FOR: Duration = Duration::days(1);

/// Who removes a **Problem**.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Remover {
    /// The **Member** it is **posted by**, logged in. Nobody else's **Problem**, and none
    /// posted by nobody, is one they can remove.
    Poster(MemberId),
    /// A maintainer, from the command line, for one of the reasons a hide takes. Any
    /// **Problem** is one they can remove.
    Maintainer(ReportReason),
}

impl Remover {
    /// The **Member** removing, when it is the poster; a maintainer is none.
    #[must_use]
    pub const fn poster(self) -> Option<MemberId> {
        match self {
            Self::Poster(member_id) => Some(member_id),
            Self::Maintainer(_) => None,
        }
    }

    /// Why a maintainer removes; the poster gives no reason.
    #[must_use]
    pub const fn reason(self) -> Option<ReportReason> {
        match self {
            Self::Poster(_) => None,
            Self::Maintainer(reason) => Some(reason),
        }
    }
}

/// A removal as the **Operator's** list of removals carries it, saved before a database
/// backup is restored so that it can be applied again afterwards (spec #249, ADR 0017): the
/// number, when it was removed, and the reason when a maintainer removed it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ListedRemoval {
    /// The **Removed** **Problem's** number.
    pub number: i64,
    /// When it was removed.
    pub removed_at: OffsetDateTime,
    /// Why a maintainer removed it; `None` when its poster did.
    pub reason: Option<ReportReason>,
}

/// The hide of a **Problem** that was **Hidden** when it was removed, as the record keeps it:
/// when and why, never the maintainer's note.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RecordedHide {
    /// When the **Problem** was hidden.
    pub hidden_at: OffsetDateTime,
    /// Why it was hidden.
    pub reason: ReportReason,
}

/// What a **Removed** **Problem** leaves behind (ADR 0022): no title, no description, no
/// **Place** and no count of **Votes**. It keeps the number taken (ADR 0018), lets the
/// Problem count toward its poster's caps while one can read it (ADR 0019), and is what the
/// **Operator** shows of a removal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemovalRecord {
    number: i64,
    posted_at: OffsetDateTime,
    removed_at: OffsetDateTime,
    posted_by: Option<MemberId>,
    removed_reason: Option<ReportReason>,
    hide: Option<RecordedHide>,
}

impl RemovalRecord {
    /// The record of the **Problem** numbered `number`, posted at `posted_at` by `posted_by`
    /// (`None` when posted by nobody), **Hidden** as `hiding` says, removed by `remover` at
    /// `removed_at`.
    ///
    /// The poster is kept only when the Problem was posted within [`POSTER_KEPT_FOR`] of its
    /// removal. A maintainer's removal keeps its reason; the poster's keeps none. A hide keeps
    /// its date and reason, and its note is dropped.
    #[must_use]
    pub fn new(
        number: i64,
        posted_at: OffsetDateTime,
        posted_by: Option<MemberId>,
        hiding: Option<&Hiding>,
        remover: Remover,
        removed_at: OffsetDateTime,
    ) -> Self {
        Self::of(
            number,
            posted_at,
            posted_by,
            hiding,
            remover.reason(),
            removed_at,
        )
    }

    /// The record `removal` left before a database backup was restored, written again for the
    /// **Problem** the restored database holds: posted at `posted_at` by `posted_by`, **Hidden**
    /// as `hiding` says. It holds the listed date and reason, and keeps the poster, the hide
    /// and nothing more by the rules of [`RemovalRecord::new`].
    #[must_use]
    pub fn again(
        posted_at: OffsetDateTime,
        posted_by: Option<MemberId>,
        hiding: Option<&Hiding>,
        removal: &ListedRemoval,
    ) -> Self {
        Self::of(
            removal.number,
            posted_at,
            posted_by,
            hiding,
            removal.reason,
            removal.removed_at,
        )
    }

    fn of(
        number: i64,
        posted_at: OffsetDateTime,
        posted_by: Option<MemberId>,
        hiding: Option<&Hiding>,
        removed_reason: Option<ReportReason>,
        removed_at: OffsetDateTime,
    ) -> Self {
        let recent = removed_at - posted_at <= POSTER_KEPT_FOR;
        Self {
            number,
            posted_at,
            removed_at,
            posted_by: posted_by.filter(|_| recent),
            removed_reason,
            hide: hiding.map(|hiding| RecordedHide {
                hidden_at: hiding.hidden_at(),
                reason: hiding.reason(),
            }),
        }
    }

    /// The **Removed** **Problem's** public number, which no other Problem ever takes.
    #[must_use]
    pub const fn number(&self) -> i64 {
        self.number
    }

    /// When the **Problem** was posted, which the posting caps count by.
    #[must_use]
    pub const fn posted_at(&self) -> OffsetDateTime {
        self.posted_at
    }

    /// When it was removed.
    #[must_use]
    pub const fn removed_at(&self) -> OffsetDateTime {
        self.removed_at
    }

    /// Who posted it, while a cap may still count it toward them.
    #[must_use]
    pub const fn posted_by(&self) -> Option<MemberId> {
        self.posted_by
    }

    /// Why a maintainer removed it; `None` when its poster did.
    #[must_use]
    pub const fn removed_reason(&self) -> Option<ReportReason> {
        self.removed_reason
    }

    /// The hide it was under when it was removed, if it was **Hidden**.
    #[must_use]
    pub const fn hide(&self) -> Option<RecordedHide> {
        self.hide
    }

    /// Forgets who posted it, as the hourly cleanup does in storage once no cap can read it.
    #[cfg(test)]
    pub(crate) const fn forget_poster(&mut self) {
        self.posted_by = None;
    }
}

#[cfg(test)]
mod tests {
    use uuid::Uuid;

    use super::*;
    use crate::problems::PostingCaps;

    const POSTED: OffsetDateTime = OffsetDateTime::UNIX_EPOCH;

    fn ana() -> MemberId {
        MemberId::new(Uuid::from_u128(1))
    }

    fn removed_by_ana_after(age: Duration) -> RemovalRecord {
        RemovalRecord::new(
            7,
            POSTED,
            Some(ana()),
            None,
            Remover::Poster(ana()),
            POSTED + age,
        )
    }

    #[test]
    fn a_poster_removing_a_recent_problem_is_recorded_as_its_poster_with_no_reason() {
        let record = removed_by_ana_after(Duration::hours(3));

        assert_eq!(record.number(), 7);
        assert_eq!(record.posted_at(), POSTED);
        assert_eq!(record.removed_at(), POSTED + Duration::hours(3));
        assert_eq!(record.posted_by(), Some(ana()));
        assert_eq!(record.removed_reason(), None);
        assert_eq!(record.hide(), None);
    }

    #[test]
    fn the_poster_is_kept_for_a_day_after_the_posting_and_not_after() {
        assert_eq!(
            removed_by_ana_after(POSTER_KEPT_FOR).posted_by(),
            Some(ana())
        );
        assert_eq!(
            removed_by_ana_after(POSTER_KEPT_FOR + Duration::SECOND).posted_by(),
            None
        );
    }

    #[test]
    fn the_poster_is_kept_as_long_as_the_longest_posting_cap_looks_back() {
        let now = POSTED + Duration::days(30);
        let caps = PostingCaps::POSTS.in_force(POSTED, now);

        assert_eq!(now - caps.counted_after(), POSTER_KEPT_FOR);
    }

    #[test]
    fn a_maintainers_removal_keeps_its_reason_and_the_hides_date_and_reason_but_not_its_note() {
        let hidden_at = POSTED + Duration::hours(1);
        let hiding = Hiding::new(ReportReason::PersonalData, "Names a neighbour", hidden_at);

        let record = RemovalRecord::new(
            7,
            POSTED,
            None,
            Some(&hiding),
            Remover::Maintainer(ReportReason::OffensiveOrIllegal),
            POSTED + Duration::hours(2),
        );

        assert_eq!(
            record.removed_reason(),
            Some(ReportReason::OffensiveOrIllegal)
        );
        assert_eq!(
            record.hide(),
            Some(RecordedHide {
                hidden_at,
                reason: ReportReason::PersonalData,
            })
        );
        assert_eq!(record.posted_by(), None);
    }

    #[test]
    fn a_removal_applied_again_holds_the_listed_date_and_reason_and_the_hide() {
        let hidden_at = POSTED + Duration::hours(1);
        let hiding = Hiding::new(
            ReportReason::SpamOrAdvertising,
            "Sells something",
            hidden_at,
        );
        let removal = ListedRemoval {
            number: 7,
            removed_at: POSTED + Duration::hours(2),
            reason: Some(ReportReason::SpamOrAdvertising),
        };

        let record = RemovalRecord::again(POSTED, Some(ana()), Some(&hiding), &removal);

        assert_eq!(
            record,
            RemovalRecord::new(
                7,
                POSTED,
                Some(ana()),
                Some(&hiding),
                Remover::Maintainer(ReportReason::SpamOrAdvertising),
                POSTED + Duration::hours(2),
            )
        );
    }

    #[test]
    fn a_posters_removal_applied_again_keeps_the_poster_only_within_a_day_of_the_posting() {
        let listed = |removed_at| ListedRemoval {
            number: 7,
            removed_at,
            reason: None,
        };
        let again = |age| RemovalRecord::again(POSTED, Some(ana()), None, &listed(POSTED + age));

        assert_eq!(
            again(POSTER_KEPT_FOR),
            removed_by_ana_after(POSTER_KEPT_FOR)
        );
        assert_eq!(again(POSTER_KEPT_FOR + Duration::SECOND).posted_by(), None);
    }
}
