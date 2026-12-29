//! What hiding a **Comment** reaches, and what showing it again brings back (ADR 0022).

use super::{CommentState, StoredComment};

/// How far a maintainer's command on a **Comment** reaches, or a removal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reach {
    /// The **Comment** alone: the **Replies** under it stay as they are.
    Alone,
    /// The **Comment** and the **Replies** under it.
    WithReplies,
}

/// A **Reply**, as a hide is judged with it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReplyState {
    pub reply: StoredComment,
    /// Whether it was **Hidden** together with the **Comment** above it, not for its own reason.
    pub hidden_with_comment: bool,
}

/// A **Comment** directly under a **Post**, or the placeholder in its place, with the **Replies**
/// under it: the rows that hiding any of them, or showing it again, is judged with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommentWithStates {
    pub comment: StoredComment,
    pub replies: Vec<ReplyState>,
}

/// Why a **Comment** cannot be hidden.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum NotHideable {
    /// No **Comment** has the number; a placeholder is none.
    #[error("no Comment has that number")]
    NoComment,
    /// It is already **Hidden**.
    #[error("the Comment is already Hidden")]
    AlreadyHidden,
}

/// Why a **Comment** cannot be shown again.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum NotShowable {
    /// No **Comment** has the number; a placeholder is none.
    #[error("no Comment has that number")]
    NoComment,
    /// It is not **Hidden**.
    #[error("the Comment is not Hidden")]
    NotHidden,
}

impl CommentWithStates {
    /// The numbers of the **Replies** that are hidden together with the one numbered `number`: with
    /// [`Reach::WithReplies`], those not **Hidden** yet, since one that is keeps its own reason. A
    /// **Reply** has none under it, so it is hidden alone either way.
    ///
    /// # Errors
    ///
    /// [`NotHideable`], and then nothing is to change, the **Replies** included.
    pub fn replies_to_hide(&self, number: i64, reach: Reach) -> Result<Vec<i64>, NotHideable> {
        match self.state_of(number) {
            None | Some(CommentState::Placeholder) => Err(NotHideable::NoComment),
            Some(CommentState::Hidden) => Err(NotHideable::AlreadyHidden),
            Some(CommentState::Shown) => Ok(self.replies_reached(number, reach, |reply| {
                reply.reply.state == CommentState::Shown
            })),
        }
    }

    /// The numbers of the **Replies** that are shown again together with the one numbered `number`:
    /// with [`Reach::WithReplies`], those **Hidden** together with it, and never one **Hidden** for
    /// its own reason.
    ///
    /// # Errors
    ///
    /// [`NotShowable`], and then nothing is to change, the **Replies** included.
    pub fn replies_to_show(&self, number: i64, reach: Reach) -> Result<Vec<i64>, NotShowable> {
        match self.state_of(number) {
            None | Some(CommentState::Placeholder) => Err(NotShowable::NoComment),
            Some(CommentState::Shown) => Err(NotShowable::NotHidden),
            Some(CommentState::Hidden) => {
                Ok(self.replies_reached(number, reach, |reply| reply.hidden_with_comment))
            }
        }
    }

    fn state_of(&self, number: i64) -> Option<CommentState> {
        std::iter::once(&self.comment)
            .chain(self.replies.iter().map(|reply| &reply.reply))
            .find(|stored| stored.number == number)
            .map(|stored| stored.state)
    }

    fn replies_reached(
        &self,
        number: i64,
        reach: Reach,
        takes: impl Fn(&ReplyState) -> bool,
    ) -> Vec<i64> {
        if reach == Reach::Alone || number != self.comment.number {
            return Vec::new();
        }
        let reached = self.replies.iter().filter(|reply| takes(reply));
        reached.map(|reply| reply.reply.number).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::CommentState::{Hidden, Placeholder, Shown};
    use super::Reach::{Alone, WithReplies};
    use super::*;

    /// The **Comment** numbered 4 in `state`, over a **Reply** in view, one **Hidden** for its own
    /// reason and one **Hidden** together with it: 7, 8 and 9.
    fn comment(state: CommentState) -> CommentWithStates {
        let reply = |number, state, hidden_with_comment| ReplyState {
            reply: StoredComment { number, state },
            hidden_with_comment,
        };
        CommentWithStates {
            comment: StoredComment { number: 4, state },
            replies: vec![
                reply(7, Shown, false),
                reply(8, Hidden, false),
                reply(9, Hidden, true),
            ],
        }
    }

    #[test]
    fn a_hide_with_replies_takes_those_not_hidden_yet_and_one_alone_takes_none() {
        assert_eq!(comment(Shown).replies_to_hide(4, WithReplies), Ok(vec![7]));
        assert_eq!(comment(Shown).replies_to_hide(4, Alone), Ok(vec![]));
        assert_eq!(comment(Shown).replies_to_hide(7, WithReplies), Ok(vec![]));
    }

    #[test]
    fn showing_with_replies_brings_back_those_hidden_together_and_alone_none() {
        assert_eq!(comment(Hidden).replies_to_show(4, WithReplies), Ok(vec![9]));
        assert_eq!(comment(Hidden).replies_to_show(4, Alone), Ok(vec![]));
        // A Reply is shown by its own number whichever way it was hidden.
        for reply in [8, 9] {
            let shown = comment(Hidden).replies_to_show(reply, WithReplies);
            assert_eq!(shown, Ok(vec![]));
        }
    }

    #[test]
    fn what_is_hidden_already_what_is_shown_and_what_is_no_comment_are_refused() {
        for reach in [Alone, WithReplies] {
            let hide = |rows: CommentWithStates, number| rows.replies_to_hide(number, reach);
            assert_eq!(hide(comment(Hidden), 4), Err(NotHideable::AlreadyHidden));
            assert_eq!(hide(comment(Shown), 8), Err(NotHideable::AlreadyHidden));
            assert_eq!(hide(comment(Placeholder), 4), Err(NotHideable::NoComment));
            assert_eq!(hide(comment(Shown), 5), Err(NotHideable::NoComment));

            let show = |rows: CommentWithStates, number| rows.replies_to_show(number, reach);
            assert_eq!(show(comment(Shown), 4), Err(NotShowable::NotHidden));
            assert_eq!(show(comment(Hidden), 7), Err(NotShowable::NotHidden));
            assert_eq!(show(comment(Placeholder), 4), Err(NotShowable::NoComment));
            assert_eq!(show(comment(Hidden), 5), Err(NotShowable::NoComment));
        }
    }
}
