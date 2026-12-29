use super::ports::{CommentRepository, CommentShownAgain};
use crate::comments::{NotShowable, Reach};
use crate::members::application::RepositoryError;

/// Why a **Comment** was not shown again. Nothing changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum UnhideCommentError {
    /// No **Comment** has the number, or it is not **Hidden**.
    #[error(transparent)]
    NotShowable(#[from] NotShowable),
    /// Storage failed.
    #[error(transparent)]
    Repository(#[from] RepositoryError),
}

/// A maintainer shows the **Hidden** **Comment** numbered `number`, a **Reply** or not, again, so a
/// mistaken **Report** costs nothing (spec #480, "Commands"; ADR 0022): when, why and the note are
/// cleared. With [`Reach::WithReplies`] so they are on each **Reply** **Hidden** together with it,
/// and never on one **Hidden** for its own reason. Alone, those stay **Hidden**, from then on each
/// for its own reason, and each can be shown by its own number.
///
/// Answers what had been recorded when it was hidden and how many **Replies** came back with it, for
/// the maintainer's log.
///
/// # Errors
///
/// [`UnhideCommentError`]: no **Comment** has the number, it is not **Hidden**, or storage failed.
pub async fn unhide_comment<C: CommentRepository>(
    comments: &C,
    number: i64,
    reach: Reach,
) -> Result<CommentShownAgain, UnhideCommentError> {
    Ok(comments.unhide(number, reach).await??)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use pollster::block_on;

    use super::super::fakes::InMemoryComments;
    use super::super::hide_comment::hide_comment;
    use super::*;
    use crate::comments::CommentState::{self, Hidden, Placeholder, Shown};
    use crate::members::application::fakes::NOW;
    use crate::problems::{Hiding, PostNumber};
    use crate::reports::ReportReason;

    const PROBLEM: PostNumber = PostNumber::problem(1);

    fn hiding() -> Hiding {
        Hiding::new(ReportReason::OffensiveOrIllegal, "", NOW)
    }

    /// A **Comment** **Hidden** together with its first **Reply**, the second one **Hidden** before
    /// for its own reason: 1 to 3.
    fn hidden_together() -> InMemoryComments {
        let comments = InMemoryComments::default()
            .with_post(PROBLEM)
            .with_comment(PROBLEM, None, Shown)
            .with_comment(PROBLEM, Some(1), Shown)
            .with_comment(PROBLEM, Some(1), Hidden);
        block_on(hide_comment(&comments, 1, Reach::WithReplies, &hiding())).unwrap();
        comments
    }

    fn states(comments: &InMemoryComments) -> Vec<CommentState> {
        let rows = comments.comments().into_iter();
        rows.map(|kept| kept.state).collect()
    }

    #[test]
    fn a_comment_shown_with_its_replies_brings_back_only_those_hidden_together_with_it() {
        let comments = hidden_together();

        let shown = block_on(unhide_comment(&comments, 1, Reach::WithReplies));

        let hiding = hiding();
        assert_eq!(shown, Ok(CommentShownAgain { hiding, replies: 1 }));
        assert_eq!(states(&comments), [Shown, Shown, Hidden]);
    }

    #[test]
    fn a_comment_shown_alone_leaves_its_replies_hidden_until_each_is_shown() {
        let comments = hidden_together();

        let shown = block_on(unhide_comment(&comments, 1, Reach::Alone)).unwrap();

        assert_eq!(shown.replies, 0);
        assert_eq!(states(&comments), [Shown, Hidden, Hidden]);
        for reply in [2, 3] {
            block_on(unhide_comment(&comments, reply, Reach::Alone)).unwrap();
        }
        assert_eq!(states(&comments), [Shown, Shown, Shown]);
    }

    #[test]
    fn a_reply_left_hidden_does_not_come_back_with_a_later_hide_of_the_comment() {
        let comments = hidden_together();
        block_on(unhide_comment(&comments, 1, Reach::Alone)).unwrap();
        block_on(hide_comment(&comments, 1, Reach::Alone, &hiding())).unwrap();

        let shown = block_on(unhide_comment(&comments, 1, Reach::WithReplies)).unwrap();

        assert_eq!(shown.replies, 0);
        assert_eq!(states(&comments), [Shown, Hidden, Hidden]);
    }

    #[test]
    fn showing_what_is_not_hidden_or_is_no_comment_changes_nothing() {
        let comments = InMemoryComments::default()
            .with_post(PROBLEM)
            .with_comment(PROBLEM, None, Shown)
            .with_comment(PROBLEM, None, Placeholder);
        let before = comments.comments();

        for (number, refused) in [
            (1, NotShowable::NotHidden),
            (2, NotShowable::NoComment),
            (3, NotShowable::NoComment),
        ] {
            let shown = block_on(unhide_comment(&comments, number, Reach::WithReplies));
            assert_eq!(shown, Err(refused.into()), "{number}");
        }

        assert_eq!(comments.comments(), before);
    }

    #[test]
    fn a_comment_that_cannot_be_shown_again_is_an_error() {
        let comments = hidden_together();
        comments.fail();

        let failed = block_on(unhide_comment(&comments, 1, Reach::Alone));

        assert_eq!(failed, Err(UnhideCommentError::Repository(RepositoryError)));
    }
}
