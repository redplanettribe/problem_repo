use super::ports::CommentRepository;
use crate::comments::{NotHideable, Reach};
use crate::members::application::RepositoryError;
use crate::problems::Hiding;

/// Why a **Comment** was not hidden. Nothing changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum HideCommentError {
    /// No **Comment** has the number, or it is already **Hidden** and keeps what was recorded then.
    #[error(transparent)]
    NotHideable(#[from] NotHideable),
    /// Storage failed.
    #[error(transparent)]
    Repository(#[from] RepositoryError),
}

/// A maintainer takes the **Comment** numbered `number`, a **Reply** or not, out of view, recording
/// `hiding` on it as on a **Post** (spec #480, "Commands"; ADR 0022). Until it is shown again only
/// the **Member** it is **posted by** reads it. The **Replies** under it are other **Members'** words
/// and stay in view, unless `reach` takes them too: then each not **Hidden** yet records the same
/// `hiding`, and that it was **Hidden** together with this one.
///
/// Answers how many **Replies** were hidden with it.
///
/// # Errors
///
/// [`HideCommentError`]: no **Comment** has the number, it is already **Hidden**, or storage failed.
pub async fn hide_comment<C: CommentRepository>(
    comments: &C,
    number: i64,
    reach: Reach,
    hiding: &Hiding,
) -> Result<u64, HideCommentError> {
    Ok(comments.hide(number, reach, hiding).await??)
}

#[cfg(test)]
mod tests {
    use pollster::block_on;

    use super::super::fakes::{InMemoryComments, KeptHide, stood_hiding};
    use super::*;
    use crate::comments::CommentState::{Hidden, Placeholder, Shown};
    use crate::members::application::fakes::NOW;
    use crate::problems::PostNumber;
    use crate::reports::ReportReason;

    const PROBLEM: PostNumber = PostNumber::problem(1);

    fn hiding() -> Hiding {
        Hiding::new(ReportReason::PersonalData, "Names a neighbour", NOW)
    }

    /// A **Comment** with a **Reply** in view and one **Hidden** for its own reason, 1 to 3, and
    /// another **Comment**, 4.
    fn thread() -> InMemoryComments {
        InMemoryComments::default()
            .with_post(PROBLEM)
            .with_comment(PROBLEM, None, Shown)
            .with_comment(PROBLEM, Some(1), Shown)
            .with_comment(PROBLEM, Some(1), Hidden)
            .with_comment(PROBLEM, None, Shown)
    }

    /// What each row records of a hide, in order.
    fn hides(comments: &InMemoryComments) -> Vec<Option<KeptHide>> {
        let rows = comments.comments().into_iter();
        rows.map(|kept| kept.hide).collect()
    }

    fn hidden(hiding: Hiding, with_comment: bool) -> Option<KeptHide> {
        Some(KeptHide {
            hiding,
            with_comment,
        })
    }

    #[test]
    fn a_comment_hidden_alone_leaves_its_replies_as_they_are() {
        let comments = thread();

        let replies = block_on(hide_comment(&comments, 1, Reach::Alone, &hiding()));

        assert_eq!(replies, Ok(0));
        let own = hidden(stood_hiding(), false);
        assert_eq!(hides(&comments), [hidden(hiding(), false), None, own, None]);
    }

    #[test]
    fn a_comment_hidden_with_its_replies_leaves_one_hidden_before_with_its_own_reason() {
        let comments = thread();

        let replies = block_on(hide_comment(&comments, 1, Reach::WithReplies, &hiding()));

        assert_eq!(replies, Ok(1));
        assert_eq!(
            hides(&comments),
            [
                hidden(hiding(), false),
                hidden(hiding(), true),
                hidden(stood_hiding(), false),
                None,
            ]
        );
    }

    #[test]
    fn hiding_a_hidden_comment_again_or_what_is_none_changes_nothing() {
        let comments = thread().with_comment(PROBLEM, None, Placeholder);
        let before = comments.comments();

        for (number, refused) in [
            (3, NotHideable::AlreadyHidden),
            (5, NotHideable::NoComment),
            (6, NotHideable::NoComment),
        ] {
            let again = block_on(hide_comment(
                &comments,
                number,
                Reach::WithReplies,
                &hiding(),
            ));
            assert_eq!(again, Err(refused.into()), "{number}");
        }

        assert_eq!(comments.comments(), before);
    }

    #[test]
    fn a_comment_that_cannot_be_hidden_is_an_error() {
        let comments = thread();
        comments.fail();

        let failed = block_on(hide_comment(&comments, 1, Reach::Alone, &hiding()));

        assert_eq!(failed, Err(HideCommentError::Repository(RepositoryError)));
    }
}
