//! What a **Removed** **Comment** leaves behind (ADR 0022): which rows go, which one stays as a
//! placeholder, whose **Votes** go, and the record. Whatever removes **Comments** in a transaction
//! of its own takes all of it from here, so that the rule is written once.

use time::OffsetDateTime;

use super::Reach;
use crate::members::MemberId;
use crate::problems::{Hiding, PostNumber, RecordedHide, poster_while_counted};
use crate::reports::ReportReason;

/// A **Comment** directly under a **Post**, or the placeholder in its place, with the **Replies**
/// under it: the rows that a removal of any of them is judged with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommentWithReplies {
    /// The number of the **Comment** or of the placeholder.
    pub number: i64,
    /// Whether it is a placeholder, which was **Removed** already.
    pub placeholder: bool,
    /// The number of each **Reply** under it, **Hidden** ones included.
    pub replies: Vec<i64>,
}

/// What becomes of the rows of a [`CommentWithReplies`] when some of them are **Removed**.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeftBehind {
    /// The **Comment** that becomes a placeholder, since a **Reply** stays under it.
    pub placeholder: Option<i64>,
    /// The numbers whose rows go, a placeholder left with no **Reply** included.
    pub gone: Vec<i64>,
    /// The numbers whose **Votes** go: every row that goes, and the one that becomes a placeholder,
    /// which holds none.
    pub votes_gone: Vec<i64>,
}

impl CommentWithReplies {
    /// The numbers that a removal of the one numbered `number` takes: a **Reply** has none under
    /// it, so it goes alone whatever `reach` says.
    #[must_use]
    pub fn reached_from(&self, number: i64, reach: Reach) -> Vec<i64> {
        let mut numbers = vec![number];
        if reach == Reach::WithReplies && number == self.number {
            numbers.extend(&self.replies);
        }
        numbers
    }

    /// What is left when the ones numbered `removed` are **Removed** at once: a **Reply** leaves no
    /// row, a **Comment** leaves a placeholder while a **Reply** stays under it and no row
    /// otherwise, and a placeholder goes with its last **Reply**. The **Votes** on each one
    /// **Removed** go, whether or not its row stays. The one place the rule is written. A number of
    /// `removed` that is none of these is ignored.
    #[must_use]
    pub fn after_removing(&self, removed: &[i64]) -> LeftBehind {
        let mut gone: Vec<i64> = self
            .replies
            .iter()
            .copied()
            .filter(|reply| removed.contains(reply))
            .collect();
        let a_reply_stays = gone.len() < self.replies.len();
        let removed = removed.contains(&self.number);
        if !a_reply_stays && (removed || self.placeholder) {
            gone.push(self.number);
        }
        let placeholder = (a_reply_stays && removed && !self.placeholder).then_some(self.number);
        LeftBehind {
            placeholder,
            votes_gone: placeholder.iter().chain(&gone).copied().collect(),
            gone,
        }
    }
}

/// A **Comment** as it is when it is **Removed**, without its text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommentToRecord {
    /// Its public number (ADR 0029).
    pub number: i64,
    /// The **Post** it is under.
    pub post: PostNumber,
    pub written_at: OffsetDateTime,
    /// Who posted it; `None` once they left the site.
    pub posted_by: Option<MemberId>,
    /// What was recorded when it was **Hidden**, if it is.
    pub hiding: Option<Hiding>,
}

/// The record of a **Removed** **Comment** (ADR 0022): nothing of its text. It lets the
/// **Comment** count toward the caps on commenting while one can read it (ADR 0019), and is what
/// the **Operator** shows of a removal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommentRemovalRecord {
    number: i64,
    post: PostNumber,
    written_at: OffsetDateTime,
    removed_at: OffsetDateTime,
    posted_by: Option<MemberId>,
    removed_reason: Option<ReportReason>,
    hide: Option<RecordedHide>,
}

impl CommentRemovalRecord {
    /// The record of `comment`, **Removed** at `removed_at`, for `removed_reason` when a maintainer
    /// did it and `None` when its **Member** did.
    ///
    /// Who posted it is kept only while a cap may count it, as for a **Post**. A hide keeps its
    /// date and reason, and its note is dropped.
    #[must_use]
    pub fn new(
        comment: &CommentToRecord,
        removed_reason: Option<ReportReason>,
        removed_at: OffsetDateTime,
    ) -> Self {
        Self {
            number: comment.number,
            post: comment.post,
            written_at: comment.written_at,
            removed_at,
            posted_by: poster_while_counted(comment.posted_by, comment.written_at, removed_at),
            removed_reason,
            hide: comment.hiding.as_ref().map(RecordedHide::from),
        }
    }

    /// The number it had, which no other **Comment** ever takes.
    #[must_use]
    pub const fn number(&self) -> i64 {
        self.number
    }

    /// The **Post** it was under.
    #[must_use]
    pub const fn post(&self) -> PostNumber {
        self.post
    }

    /// When it was written, which the caps on commenting count by.
    #[must_use]
    pub const fn written_at(&self) -> OffsetDateTime {
        self.written_at
    }

    /// When it was **Removed**.
    #[must_use]
    pub const fn removed_at(&self) -> OffsetDateTime {
        self.removed_at
    }

    /// Who posted it, while a cap may still count it toward them.
    #[must_use]
    pub const fn posted_by(&self) -> Option<MemberId> {
        self.posted_by
    }

    /// Why a maintainer removed it; `None` when its **Member** did.
    #[must_use]
    pub const fn removed_reason(&self) -> Option<ReportReason> {
        self.removed_reason
    }

    /// The hide it was under when it was **Removed**, if it was **Hidden**.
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
    use time::Duration;
    use uuid::Uuid;

    use super::*;
    use crate::comments::COMMENT_CAPS;
    use crate::problems::POSTER_KEPT_FOR;

    const WRITTEN: OffsetDateTime = OffsetDateTime::UNIX_EPOCH;

    /// The **Comment** numbered 4 with `replies` under it.
    fn comment(replies: &[i64]) -> CommentWithReplies {
        CommentWithReplies {
            number: 4,
            placeholder: false,
            replies: replies.to_vec(),
        }
    }

    /// The placeholder numbered 4 with `replies` under it.
    fn placeholder(replies: &[i64]) -> CommentWithReplies {
        CommentWithReplies {
            placeholder: true,
            ..comment(replies)
        }
    }

    fn left(placeholder: Option<i64>, gone: &[i64], votes_gone: &[i64]) -> LeftBehind {
        LeftBehind {
            placeholder,
            gone: gone.to_vec(),
            votes_gone: votes_gone.to_vec(),
        }
    }

    #[test]
    fn what_stays_under_a_comment_decides_what_a_removal_leaves() {
        let cases = [
            // A Comment, with no Replies and with some: its Votes go though a placeholder stays.
            (comment(&[]), vec![4], left(None, &[4], &[4])),
            (comment(&[7, 9]), vec![4], left(Some(4), &[], &[4])),
            // A Reply, the last one included: the Comment stays as it was.
            (comment(&[7, 9]), vec![7], left(None, &[7], &[7])),
            (comment(&[7]), vec![7], left(None, &[7], &[7])),
            // Under a placeholder, a Reply and then the last one.
            (placeholder(&[7, 9]), vec![9], left(None, &[9], &[9])),
            (placeholder(&[9]), vec![9], left(None, &[9, 4], &[9, 4])),
            // Several at once: every one, and some with one that stays.
            (
                comment(&[7, 9]),
                vec![4, 7, 9],
                left(None, &[7, 9, 4], &[7, 9, 4]),
            ),
            (comment(&[7, 9]), vec![4, 9], left(Some(4), &[9], &[4, 9])),
            // A placeholder is not Removed twice.
            (placeholder(&[7]), vec![4], left(None, &[], &[])),
        ];
        for (rows, removed, left) in cases {
            assert_eq!(
                rows.after_removing(&removed),
                left,
                "{removed:?} of {rows:?}"
            );
        }
    }

    fn ana() -> MemberId {
        MemberId::new(Uuid::from_u128(1))
    }

    fn by_ana(hiding: Option<Hiding>) -> CommentToRecord {
        CommentToRecord {
            number: 7,
            post: PostNumber::solution(3),
            written_at: WRITTEN,
            posted_by: Some(ana()),
            hiding,
        }
    }

    #[test]
    fn the_record_holds_the_number_the_post_the_dates_and_who_posted_it() {
        let removed_at = WRITTEN + Duration::hours(3);

        let record = CommentRemovalRecord::new(&by_ana(None), None, removed_at);

        assert_eq!(record.number(), 7);
        assert_eq!(record.post(), PostNumber::solution(3));
        assert_eq!(record.written_at(), WRITTEN);
        assert_eq!(record.removed_at(), removed_at);
        assert_eq!(record.posted_by(), Some(ana()));
        assert_eq!(record.removed_reason(), None);
        assert_eq!(record.hide(), None);
    }

    #[test]
    fn a_maintainers_removal_keeps_its_reason_and_the_hides_date_and_reason() {
        let hidden_at = WRITTEN + Duration::hours(1);
        let hiding = Hiding::new(ReportReason::PersonalData, "Names a neighbour", hidden_at);

        let record = CommentRemovalRecord::new(
            &by_ana(Some(hiding)),
            Some(ReportReason::OffensiveOrIllegal),
            WRITTEN + Duration::hours(2),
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
    }

    #[test]
    fn who_posted_it_is_kept_exactly_as_long_as_a_cap_on_commenting_looks_back() {
        let removed_after =
            |age| CommentRemovalRecord::new(&by_ana(None), None, WRITTEN + age).posted_by();
        assert_eq!(removed_after(POSTER_KEPT_FOR), Some(ana()));
        assert_eq!(removed_after(POSTER_KEPT_FOR + Duration::SECOND), None);

        let now = WRITTEN + Duration::days(30);
        let caps = COMMENT_CAPS.in_force(WRITTEN, now);
        assert_eq!(now - caps.counted_after(), POSTER_KEPT_FOR);
    }
}
