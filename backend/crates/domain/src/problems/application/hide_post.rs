use super::ports::{PostRepository, PostState};
use crate::members::application::RepositoryError;
use crate::problems::{Hiding, PostNumber};

/// Why a **Post** was not hidden. Nothing changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum HidePostError {
    /// No **Post** of that kind has the number.
    #[error("no Post of that kind has that number")]
    NoPost,
    /// The **Post** is already **Hidden**; what was recorded then is kept.
    #[error("the Post is already Hidden")]
    AlreadyHidden,
    /// Storage failed.
    #[error(transparent)]
    Repository(#[from] RepositoryError),
}

/// A maintainer takes `post`, of either kind, out of view, recording `hiding` on it (spec #202,
/// spec #333). Until it is shown again, its address answers like one that never existed to
/// everyone but the **Member** it is **posted by** (ADR 0018), and no list but their own **Public
/// page** shows it. What hangs from it stays, the statements that a **Solution** addresses a
/// **Problem** included, so showing it again brings everything back.
///
/// # Errors
///
/// [`HidePostError`]: no **Post** of that kind has the number, it is already **Hidden**, or
/// storage failed.
pub async fn hide_post<P: PostRepository>(
    posts: &P,
    post: PostNumber,
    hiding: &Hiding,
) -> Result<(), HidePostError> {
    match posts.state(post).await? {
        None => Err(HidePostError::NoPost),
        Some(PostState::Hidden(_)) => Err(HidePostError::AlreadyHidden),
        // Another hide may land between the read and the write; the write then refuses.
        Some(PostState::Shown) if posts.hide(post, hiding).await? => Ok(()),
        Some(PostState::Shown) => Err(HidePostError::AlreadyHidden),
    }
}

#[cfg(test)]
mod tests {
    use pollster::block_on;
    use time::{Duration, OffsetDateTime};

    use super::super::fakes::InMemoryPosts;
    use super::*;
    use crate::reports::ReportReason;

    const NOW: OffsetDateTime = OffsetDateTime::UNIX_EPOCH;

    fn hiding() -> Hiding {
        Hiding::new(ReportReason::PersonalData, "Names a neighbour", NOW)
    }

    /// A **Problem** and a **Solution** with the same number, both shown.
    fn site() -> InMemoryPosts {
        InMemoryPosts::default()
            .with_post(PostNumber::problem(1), PostState::Shown)
            .with_post(PostNumber::solution(1), PostState::Shown)
    }

    #[test]
    fn a_shown_post_is_hidden_with_what_was_recorded_and_not_the_other_kinds_with_its_number() {
        let hidden = PostState::Hidden(hiding());
        for (post, states) in [
            (PostNumber::problem(1), [hidden.clone(), PostState::Shown]),
            (PostNumber::solution(1), [PostState::Shown, hidden]),
        ] {
            let posts = site();

            assert_eq!(block_on(hide_post(&posts, post, &hiding())), Ok(()));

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
    fn hiding_a_number_no_post_of_that_kind_has_changes_nothing() {
        let posts = site().with_post(PostNumber::problem(2), PostState::Shown);
        let before = posts.states();

        let hidden = block_on(hide_post(&posts, PostNumber::solution(2), &hiding()));

        assert_eq!(hidden, Err(HidePostError::NoPost));
        assert_eq!(posts.states(), before);
    }

    #[test]
    fn hiding_a_hidden_post_again_keeps_what_was_recorded_first() {
        let post = PostNumber::problem(1);
        let posts = InMemoryPosts::default().with_post(post, PostState::Hidden(hiding()));
        let later = Hiding::new(
            ReportReason::SpamOrAdvertising,
            "",
            NOW + Duration::hours(1),
        );

        let again = block_on(hide_post(&posts, post, &later));

        assert_eq!(again, Err(HidePostError::AlreadyHidden));
        assert_eq!(posts.states(), [(post, PostState::Hidden(hiding()))]);
    }

    #[test]
    fn a_post_that_cannot_be_hidden_is_an_error() {
        let posts = site();
        posts.fail();

        let hidden = block_on(hide_post(&posts, PostNumber::problem(1), &hiding()));

        assert_eq!(hidden, Err(HidePostError::Repository(RepositoryError)));
    }
}
