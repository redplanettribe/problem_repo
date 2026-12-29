use time::{Duration, OffsetDateTime};

use crate::members::MemberId;
use crate::problems::{Hiding, PostKind};
use crate::reports::ReportReason;

/// How long after a post was posted the record of its removal names its poster: the longest
/// window a posting cap looks back, so a **Removed** post counts toward its poster's caps
/// exactly as long as a cap can read it (spec #249, ADR 0022). A post posted longer ago than
/// this when it is removed is recorded with no poster at all.
pub const POSTER_KEPT_FOR: Duration = Duration::days(1);

/// `posted_by` while a record of a removal at `removed_at` may name them, for something posted at
/// `posted_at`: within [`POSTER_KEPT_FOR`] of it.
pub(crate) fn poster_while_counted(
    posted_by: Option<MemberId>,
    posted_at: OffsetDateTime,
    removed_at: OffsetDateTime,
) -> Option<MemberId> {
    posted_by.filter(|_| removed_at - posted_at <= POSTER_KEPT_FOR)
}

/// Who removes a post of either kind, a **Problem** or a **Solution**, or a **Comment**.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Remover {
    /// The **Member** it is **posted by**, logged in. Nobody else's post, and none posted by
    /// nobody, is one they can remove.
    Poster(MemberId),
    /// A maintainer, from the command line, for one of the reasons a hide takes. Any
    /// post is one they can remove.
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
/// number, when it was removed, and the reason when a maintainer removed it. Each kind of post
/// has a list of its own, and so have the **Comments**, so this does not say which it is of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ListedRemoval {
    /// The number of the **Removed** post or **Comment**.
    pub number: i64,
    /// When it was removed.
    pub removed_at: OffsetDateTime,
    /// Why a maintainer removed it; `None` when the **Member** it was posted by did.
    pub reason: Option<ReportReason>,
}

/// The hide of a post that was **Hidden** when it was removed, as the record keeps it:
/// when and why, never the maintainer's note.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RecordedHide {
    /// When the post was hidden.
    pub hidden_at: OffsetDateTime,
    /// Why it was hidden.
    pub reason: ReportReason,
}

impl From<&Hiding> for RecordedHide {
    fn from(hiding: &Hiding) -> Self {
        Self {
            hidden_at: hiding.hidden_at(),
            reason: hiding.reason(),
        }
    }
}

/// What a **Removed** post leaves behind (ADR 0022): its kind and number, and none of its
/// content, such as a **Problem's** title or a **Solution's** **Repository**. It keeps the
/// number taken among the posts of its kind (ADR 0018), lets the post count toward its poster's
/// caps on that kind while one can read it (ADR 0019), and is what the **Operator** shows of a
/// removal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemovalRecord {
    kind: PostKind,
    number: i64,
    posted_at: OffsetDateTime,
    removed_at: OffsetDateTime,
    posted_by: Option<MemberId>,
    removed_reason: Option<ReportReason>,
    hide: Option<RecordedHide>,
}

impl RemovalRecord {
    /// The record of the post of `kind` numbered `number`, posted at `posted_at` by `posted_by`
    /// (`None` when posted by nobody), **Hidden** as `hiding` says, removed by `remover` at
    /// `removed_at`.
    ///
    /// The poster is kept only when the post was posted within [`POSTER_KEPT_FOR`] of its
    /// removal. A maintainer's removal keeps its reason; the poster's keeps none. A hide keeps
    /// its date and reason, and its note is dropped.
    #[must_use]
    pub fn new(
        kind: PostKind,
        number: i64,
        posted_at: OffsetDateTime,
        posted_by: Option<MemberId>,
        hiding: Option<&Hiding>,
        remover: Remover,
        removed_at: OffsetDateTime,
    ) -> Self {
        Self::of(
            kind,
            number,
            posted_at,
            posted_by,
            hiding,
            remover.reason(),
            removed_at,
        )
    }

    /// The record `removal` left before a database backup was restored, written again for the
    /// post of `kind` the restored database holds: posted at `posted_at` by `posted_by`,
    /// **Hidden** as `hiding` says. It holds the listed date and reason, and keeps the poster,
    /// the hide and nothing more by the rules of [`RemovalRecord::new`].
    #[must_use]
    pub fn again(
        kind: PostKind,
        posted_at: OffsetDateTime,
        posted_by: Option<MemberId>,
        hiding: Option<&Hiding>,
        removal: &ListedRemoval,
    ) -> Self {
        Self::of(
            kind,
            removal.number,
            posted_at,
            posted_by,
            hiding,
            removal.reason,
            removal.removed_at,
        )
    }

    fn of(
        kind: PostKind,
        number: i64,
        posted_at: OffsetDateTime,
        posted_by: Option<MemberId>,
        hiding: Option<&Hiding>,
        removed_reason: Option<ReportReason>,
        removed_at: OffsetDateTime,
    ) -> Self {
        Self {
            kind,
            number,
            posted_at,
            removed_at,
            posted_by: poster_while_counted(posted_by, posted_at, removed_at),
            removed_reason,
            hide: hiding.map(RecordedHide::from),
        }
    }

    /// Whether a **Problem** or a **Solution** was removed.
    #[must_use]
    pub const fn kind(&self) -> PostKind {
        self.kind
    }

    /// The **Removed** post's public number, which no other post of its kind ever takes.
    #[must_use]
    pub const fn number(&self) -> i64 {
        self.number
    }

    /// When the post was posted, which the posting caps count by.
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
            PostKind::Problem,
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
    fn a_removed_solution_is_told_apart_from_the_problem_with_its_number() {
        let removed = |kind| {
            let remover = Remover::Poster(ana());
            RemovalRecord::new(kind, 7, POSTED, Some(ana()), None, remover, POSTED)
        };

        assert_eq!(removed(PostKind::Solution).kind(), PostKind::Solution);
        assert_eq!(removed(PostKind::Problem).kind(), PostKind::Problem);
        assert_ne!(removed(PostKind::Solution), removed(PostKind::Problem));
    }

    #[test]
    fn a_maintainer_removes_a_hidden_solution_and_its_removal_applied_again_is_the_same() {
        let hiding = Hiding::new(ReportReason::SpamOrAdvertising, "Sells something", POSTED);
        let removal = ListedRemoval {
            number: 7,
            removed_at: POSTED + Duration::hours(2),
            reason: Some(ReportReason::Other),
        };

        let record = RemovalRecord::new(
            PostKind::Solution,
            removal.number,
            POSTED,
            Some(ana()),
            Some(&hiding),
            Remover::Maintainer(ReportReason::Other),
            removal.removed_at,
        );

        assert_eq!(record.removed_reason(), Some(ReportReason::Other));
        assert_eq!(
            record.hide(),
            Some(RecordedHide {
                hidden_at: POSTED,
                reason: ReportReason::SpamOrAdvertising,
            })
        );
        assert_eq!(
            RemovalRecord::again(
                PostKind::Solution,
                POSTED,
                Some(ana()),
                Some(&hiding),
                &removal
            ),
            record
        );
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
            PostKind::Problem,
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

        let record = RemovalRecord::again(
            PostKind::Problem,
            POSTED,
            Some(ana()),
            Some(&hiding),
            &removal,
        );

        assert_eq!(
            record,
            RemovalRecord::new(
                PostKind::Problem,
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
        let again = |age| {
            RemovalRecord::again(
                PostKind::Problem,
                POSTED,
                Some(ana()),
                None,
                &listed(POSTED + age),
            )
        };

        assert_eq!(
            again(POSTER_KEPT_FOR),
            removed_by_ana_after(POSTER_KEPT_FOR)
        );
        assert_eq!(again(POSTER_KEPT_FOR + Duration::SECOND).posted_by(), None);
    }
}
