//! Where a **Reply** hangs and when one may be written (ADR 0029).

/// The most **Replies** one **Comment** may have under it, **Hidden** ones counted, so that
/// showing them again never passes it.
pub const REPLIES_PER_COMMENT_MAX: usize = 100;

/// What the row of a **Comment** is now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommentState {
    /// Anyone can see it.
    Shown,
    /// It is **Hidden**.
    Hidden,
    /// It was **Removed** and had **Replies**: only its place in the thread is left (ADR 0022).
    Placeholder,
}

/// A **Comment** or a placeholder, as stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StoredComment {
    /// Its public number, one sequence for the whole site (ADR 0029).
    pub number: i64,
    pub state: CommentState,
}

/// The **Comment** a **Reply** is sent to, which may be a **Reply** itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AnsweredComment {
    /// The one with the number the **Reply** was sent to.
    pub comment: StoredComment,
    /// The one above it, when it is a **Reply** itself.
    pub above: Option<StoredComment>,
}

/// Why a **Comment** takes no **Reply**.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum NotAnswerable {
    /// The number is a placeholder's, which is no **Comment** any more.
    #[error("the number is a placeholder's")]
    NoComment,
    /// The **Comment** answered is **Hidden**, or the one the **Reply** would hang under is.
    #[error("the Comment answered is Hidden")]
    Hidden,
    /// The one it would hang under has [`REPLIES_PER_COMMENT_MAX`] **Replies**.
    #[error("the Comment has as many Replies as it takes")]
    Full,
}

impl AnsweredComment {
    /// The number of the **Comment** a **Reply** to this one hangs under: this one's, or that of
    /// the one above it when this is a **Reply** itself, so there is one level of **Replies**.
    #[must_use]
    pub const fn hangs_under(&self) -> i64 {
        match self.above {
            Some(above) => above.number,
            None => self.comment.number,
        }
    }

    /// Whether a **Reply** to this one may be written, when the **Comment** it would hang under
    /// has `replies` **Replies**, **Hidden** ones counted. The one place the rule is written.
    ///
    /// Under a placeholder it may, through a **Reply** that remains there.
    ///
    /// # Errors
    ///
    /// [`NotAnswerable`], in the order of its variants.
    pub const fn judge(&self, replies: usize) -> Result<(), NotAnswerable> {
        if let Err(refused) = self.judge_open() {
            return Err(refused);
        }
        if replies >= REPLIES_PER_COMMENT_MAX {
            return Err(NotAnswerable::Full);
        }
        Ok(())
    }

    /// Whether this one is there and not **Hidden**, whatever number of **Replies** it has: the
    /// part of [`Self::judge`] a write asks before it looks for a repeat, since the last **Reply**
    /// that fits, sent twice, is a repeat and not one too many.
    ///
    /// # Errors
    ///
    /// [`NotAnswerable::NoComment`] or [`NotAnswerable::Hidden`], in that order.
    pub const fn judge_open(&self) -> Result<(), NotAnswerable> {
        if matches!(self.comment.state, CommentState::Placeholder) {
            return Err(NotAnswerable::NoComment);
        }
        if self.is_hidden() {
            return Err(NotAnswerable::Hidden);
        }
        Ok(())
    }

    /// Whether this one or the one above it is **Hidden**.
    const fn is_hidden(&self) -> bool {
        matches!(self.comment.state, CommentState::Hidden)
            || matches!(
                self.above,
                Some(StoredComment {
                    state: CommentState::Hidden,
                    ..
                })
            )
    }
}

#[cfg(test)]
mod tests {
    use super::CommentState::{Hidden, Placeholder, Shown};
    use super::*;

    /// The **Comment** numbered 4, directly under its **Post**.
    const fn comment(state: CommentState) -> AnsweredComment {
        AnsweredComment {
            comment: StoredComment { number: 4, state },
            above: None,
        }
    }

    /// The **Reply** numbered 9, under the **Comment** numbered 4.
    const fn reply(state: CommentState, above: CommentState) -> AnsweredComment {
        AnsweredComment {
            comment: StoredComment { number: 9, state },
            above: Some(StoredComment {
                number: 4,
                state: above,
            }),
        }
    }

    #[test]
    fn a_reply_hangs_under_the_comment_whether_sent_to_it_or_to_a_reply() {
        assert_eq!(comment(Shown).hangs_under(), 4);
        assert_eq!(reply(Shown, Shown).hangs_under(), 4);
    }

    #[test]
    fn what_is_answered_and_what_is_above_it_decide_whether_a_reply_is_taken() {
        let cases = [
            (comment(Shown), Ok(())),
            (comment(Hidden), Err(NotAnswerable::Hidden)),
            (comment(Placeholder), Err(NotAnswerable::NoComment)),
            (reply(Shown, Shown), Ok(())),
            (reply(Shown, Placeholder), Ok(())),
            (reply(Shown, Hidden), Err(NotAnswerable::Hidden)),
            (reply(Hidden, Shown), Err(NotAnswerable::Hidden)),
            (reply(Hidden, Placeholder), Err(NotAnswerable::Hidden)),
        ];
        for (answered, judged) in cases {
            assert_eq!(answered.judge(0), judged, "{answered:?}");
            assert_eq!(answered.judge_open(), judged, "{answered:?}");
        }
    }

    #[test]
    fn a_comment_with_99_replies_takes_one_more_and_one_with_100_does_not() {
        for answered in [
            comment(Shown),
            reply(Shown, Shown),
            reply(Shown, Placeholder),
        ] {
            assert_eq!(answered.judge(99), Ok(()));
            assert_eq!(answered.judge(100), Err(NotAnswerable::Full));
        }
    }

    #[test]
    fn a_hidden_comment_is_told_before_a_full_one() {
        assert_eq!(comment(Hidden).judge(100), Err(NotAnswerable::Hidden));
    }
}
