use super::ports::CommentVoteRepository;
use crate::members::application::RepositoryError;

/// Deletes every **Vote** on the placeholder of a **Removed** **Comment** (spec #516, "Rollback").
/// A removal takes the **Votes** with it, so none is ever there, except after a rollback: the
/// release before **Votes** on **Comments** removes a **Comment** with **Replies** without knowing
/// that it holds any.
///
/// The hourly cleanup runs it (ADR 0011).
///
/// # Errors
///
/// [`RepositoryError`] when storage failed; the next run does it.
pub async fn delete_votes_on_placeholders<V: CommentVoteRepository>(
    votes: &V,
) -> Result<(), RepositoryError> {
    votes.delete_on_placeholders().await
}

#[cfg(test)]
mod tests {
    use pollster::block_on;

    use super::super::fakes::InMemoryComments;
    use super::*;
    use crate::comments::CommentState::{Hidden, Placeholder, Shown};
    use crate::members::application::fakes::member;
    use crate::problems::PostNumber;

    const PROBLEM: PostNumber = PostNumber::problem(1);

    /// A placeholder, numbered 1, the **Reply** under it and a **Hidden** **Comment**, each with a
    /// **Vote** of Ana's.
    fn voted() -> InMemoryComments {
        let comments = InMemoryComments::default()
            .with_post(PROBLEM)
            .with_comment(PROBLEM, None, Placeholder)
            .with_comment(PROBLEM, Some(1), Shown)
            .with_comment(PROBLEM, None, Hidden);
        (1..=3).fold(comments, |comments, number| {
            comments.with_vote(number, &member(1, "ana"))
        })
    }

    #[test]
    fn those_on_a_placeholder_go_and_those_on_a_reply_under_it_and_on_a_hidden_comment_stay() {
        let comments = voted();

        assert_eq!(block_on(delete_votes_on_placeholders(&comments)), Ok(()));

        let ana = member(1, "ana").id();
        assert_eq!(comments.votes(), [(2, ana), (3, ana)]);
    }

    #[test]
    fn a_failing_repository_is_an_error() {
        let comments = voted();
        comments.fail();

        let deleted = block_on(delete_votes_on_placeholders(&comments));

        assert_eq!(deleted, Err(RepositoryError));
    }
}
