use super::ports::{PostRepository, PostState};
use crate::members::application::RepositoryError;
use crate::problems::{Hiding, PostNumber};

/// Why a **Post** was not shown again. Nothing changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum UnhidePostError {
    /// No **Post** of that kind has the number.
    #[error("no Post of that kind has that number")]
    NoPost,
    /// The **Post** is not **Hidden**.
    #[error("the Post is not Hidden")]
    NotHidden,
    /// Storage failed.
    #[error(transparent)]
    Repository(#[from] RepositoryError),
}

/// A maintainer shows `post`, a **Hidden** one of either kind, again, so a mistaken **Report**
/// costs nothing (spec #202, spec #333): when, why and the note are cleared, and it gets its
/// address back (ADR 0018).
///
/// Answers what had been recorded when it was hidden, for the maintainer's log.
///
/// # Errors
///
/// [`UnhidePostError`]: no **Post** of that kind has the number, it is not **Hidden**, or
/// storage failed.
pub async fn unhide_post<P: PostRepository>(
    posts: &P,
    post: PostNumber,
) -> Result<Hiding, UnhidePostError> {
    match posts.state(post).await? {
        None => Err(UnhidePostError::NoPost),
        Some(PostState::Shown) => Err(UnhidePostError::NotHidden),
        // Another unhide may land between the read and the write; the write then refuses.
        Some(PostState::Hidden(hiding)) if posts.unhide(post).await? => Ok(hiding),
        Some(PostState::Hidden(_)) => Err(UnhidePostError::NotHidden),
    }
}

#[cfg(test)]
mod tests {
    use pollster::block_on;
    use time::OffsetDateTime;

    use super::super::fakes::InMemoryPosts;
    use super::*;
    use crate::reports::ReportReason;

    const NOW: OffsetDateTime = OffsetDateTime::UNIX_EPOCH;

    fn hiding() -> Hiding {
        Hiding::new(ReportReason::OffensiveOrIllegal, "", NOW)
    }

    /// A **Problem** and a **Solution** with the same number, both **Hidden**.
    fn site() -> InMemoryPosts {
        InMemoryPosts::default()
            .with_post(PostNumber::problem(1), PostState::Hidden(hiding()))
            .with_post(PostNumber::solution(1), PostState::Hidden(hiding()))
    }

    #[test]
    fn a_hidden_post_is_shown_again_and_not_the_other_kinds_with_its_number() {
        let hidden = PostState::Hidden(hiding());
        for (post, states) in [
            (PostNumber::problem(1), [PostState::Shown, hidden.clone()]),
            (PostNumber::solution(1), [hidden, PostState::Shown]),
        ] {
            let posts = site();

            assert_eq!(block_on(unhide_post(&posts, post)), Ok(hiding()));

            let [problem, solution] = states;
            assert_eq!(
                posts.states(),
                [
                    (PostNumber::problem(1), problem),
                    (PostNumber::solution(1), solution)
                ]
            );
        }
    }

    #[test]
    fn showing_a_number_no_post_of_that_kind_has_changes_nothing() {
        let posts = site().with_post(PostNumber::problem(2), PostState::Hidden(hiding()));
        let before = posts.states();

        let shown = block_on(unhide_post(&posts, PostNumber::solution(2)));

        assert_eq!(shown, Err(UnhidePostError::NoPost));
        assert_eq!(posts.states(), before);
    }

    #[test]
    fn showing_a_post_that_is_not_hidden_is_refused() {
        let post = PostNumber::problem(1);
        let posts = InMemoryPosts::default().with_post(post, PostState::Shown);

        let shown = block_on(unhide_post(&posts, post));

        assert_eq!(shown, Err(UnhidePostError::NotHidden));
        assert_eq!(posts.states(), [(post, PostState::Shown)]);
    }

    #[test]
    fn a_post_that_cannot_be_shown_again_is_an_error() {
        let posts = site();
        posts.fail();

        let shown = block_on(unhide_post(&posts, PostNumber::problem(1)));

        assert_eq!(shown, Err(UnhidePostError::Repository(RepositoryError)));
    }
}
