use time::OffsetDateTime;

use super::ports::{CommentEditing, CommentRepository};
use crate::comments::{CommentText, CommentTextError};
use crate::members::Member;
use crate::members::application::{MemberRepository, RepositoryError, may_write};

/// A **Member** saving the edit form of a **Comment**, a **Reply** or not.
#[derive(Debug, Clone, Copy)]
pub struct EditCommentRequest<'a> {
    /// The **Member** who edits it, logged in.
    pub member: &'a Member,
    /// The version of the **Privacy notice** in force.
    pub consent_version: u32,
    /// The public number of the **Comment** edited (ADR 0029).
    pub number: i64,
    /// The text, as typed.
    pub text: &'a str,
}

/// What became of an edit that was not refused. Either way the **Member** is told it was saved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommentEdited {
    /// The text was written over the one stored, and the **Comment** marked edited.
    Saved,
    /// The text, once cleaned, is exactly the one stored: nothing was written and no mark set.
    Unchanged,
}

/// Why a **Comment** was not edited. Nothing was written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum EditCommentError {
    /// The **Member's** consent is to an older **Privacy notice**, which they must accept again
    /// first (ADR 0014).
    #[error("the Member's consent is to an older Privacy notice")]
    ConsentNotCurrent,
    /// The **Member** is **Blocked** (ADR 0020).
    #[error("the Member is Blocked")]
    Blocked,
    /// No **Comment** the **Member** posted has the number, whoever else's one does: neither does a
    /// placeholder.
    #[error("no Comment the Member posted has that number")]
    NoComment,
    /// The **Post** it is under is **Hidden**, where nobody writes.
    #[error("the Post is Hidden")]
    HiddenPost,
    /// The **Comment** is **Hidden**, so what a maintainer reviews does not change under them.
    #[error("the Comment is Hidden")]
    Hidden,
    /// What was typed breaks a rule of the text.
    #[error(transparent)]
    Text(#[from] CommentTextError),
    /// The **Member** left the site while editing.
    #[error("the Member left the site")]
    NoMember,
    /// Storage failed.
    #[error(transparent)]
    Repository(#[from] RepositoryError),
}

/// A **Member** edits the text of a **Comment** they posted, at `now`, however old it is (spec #480,
/// "Editing"). What they send overwrites what was stored, which is kept nowhere (ADR 0022).
///
/// The checks run in this order, and the first that fails answers: the **Member's** consent is to
/// the **Privacy notice** in force; they may write, as [`may_write`] answers; the number names a
/// **Comment** they posted; its **Post** is not **Hidden**, nor is it; and the text keeps its rules,
/// once cleaned. The last four are as [`CommentRepository::edit`] judges them, in one step. A
/// **Reply** in view under a **Hidden** **Comment** is edited like any other.
///
/// An edit that changes nothing writes nothing and sets no mark, and is a success. No cap counts an
/// edit, and it is not compared with the **Member's** other **Comments** as a repeat (ADR 0019).
///
/// # Errors
///
/// [`EditCommentError`], naming the first check that failed, or that the **Member** left the site
/// meanwhile, or that storage failed.
pub async fn edit_comment<M: MemberRepository, C: CommentRepository>(
    members: &M,
    comments: &C,
    request: EditCommentRequest<'_>,
    now: OffsetDateTime,
) -> Result<CommentEdited, EditCommentError> {
    let member = request.member;
    if !member.consent_is_current(request.consent_version) {
        return Err(EditCommentError::ConsentNotCurrent);
    }
    if !may_write(members, member.id(), now).await? {
        return Err(EditCommentError::Blocked);
    }
    let text = CommentText::new(request.text);
    let editing = comments
        .edit(request.number, member.id(), text.as_ref().ok(), now)
        .await?;
    match editing {
        CommentEditing::Edited => Ok(CommentEdited::Saved),
        CommentEditing::Unchanged => Ok(CommentEdited::Unchanged),
        // A repository refuses only a text that was judged so; a sound one refused is its failure.
        CommentEditing::Refused => Err(text
            .err()
            .map_or(EditCommentError::Repository(RepositoryError), Into::into)),
        CommentEditing::Hidden => Err(EditCommentError::Hidden),
        CommentEditing::HiddenPost => Err(EditCommentError::HiddenPost),
        CommentEditing::NoComment => Err(EditCommentError::NoComment),
        CommentEditing::NoMember => Err(EditCommentError::NoMember),
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use pollster::block_on;
    use time::Duration;

    use super::super::fakes::InMemoryComments;
    use super::*;
    use crate::comments::CommentState::{Hidden, Placeholder, Shown};
    use crate::members::Block;
    use crate::members::application::fakes::{InMemoryMembers, NOW, address, member};
    use crate::problems::PostNumber;
    use crate::reports::ReportReason;

    /// The version of the **Privacy notice** the fake Members consented to.
    const IN_FORCE: u32 = 1;
    const PROBLEM: PostNumber = PostNumber::problem(1);
    const SOLUTION: PostNumber = PostNumber::solution(1);
    /// The text every **Comment** of the fake stands with.
    const STORED: &str = "Hola";

    fn ana() -> Member {
        member(1, "ana")
    }

    fn beto() -> Member {
        member(2, "beto")
    }

    fn site() -> InMemoryMembers {
        InMemoryMembers::default().with_login(&address("ana"), &ana())
    }

    fn blocked_ana() -> InMemoryMembers {
        let block = Block::new(ReportReason::SpamOrAdvertising, None, NOW).unwrap();
        site().with_block(&address("ana"), block)
    }

    fn later() -> OffsetDateTime {
        NOW + Duration::days(300)
    }

    /// Ana's **Comment**, numbered 1, under an open **Problem**.
    fn anas_comment() -> InMemoryComments {
        InMemoryComments::default()
            .with_post(PROBLEM)
            .with_comment_by(&ana(), PROBLEM, None, Shown)
    }

    /// Ana, on `members`, saves `text` over the **Comment** numbered `number`, long after it was
    /// written.
    fn save(
        members: &InMemoryMembers,
        comments: &InMemoryComments,
        number: i64,
        text: &str,
    ) -> Result<CommentEdited, EditCommentError> {
        let request = EditCommentRequest {
            member: &ana(),
            consent_version: IN_FORCE,
            number,
            text,
        };
        block_on(edit_comment(members, comments, request, later()))
    }

    /// Asserts that Ana's edit of the one numbered `number` is refused as `refusal`, whatever its
    /// text, and that nothing changes.
    fn assert_refused(comments: &InMemoryComments, number: i64, refusal: EditCommentError) {
        let before = comments.comments();
        for text in ["Otro", ""] {
            assert_eq!(save(&site(), comments, number, text), Err(refusal));
        }
        assert_eq!(comments.comments(), before);
    }

    #[test]
    fn a_member_edits_their_comment_and_their_reply_long_after_writing_them() {
        let comments = anas_comment().with_comment_by(&ana(), PROBLEM, Some(1), Shown);

        for number in [1, 2] {
            let edited = save(
                &site(),
                &comments,
                number,
                " Funciona.\r\n\r\n\r\nGracias. ",
            );

            assert_eq!(edited, Ok(CommentEdited::Saved));
        }
        for kept in comments.comments() {
            let (written, by) = kept.written.unwrap();
            assert_eq!(written.text.as_str(), "Funciona.\n\nGracias.");
            assert_eq!((written.written_at, by), (NOW, ana().id()));
            assert_eq!(kept.edited_at, Some(later()));
        }
    }

    #[test]
    fn the_same_text_once_cleaned_writes_nothing_and_sets_no_mark() {
        let comments = anas_comment();
        let before = comments.comments();

        let edited = save(&site(), &comments, 1, "  Hola \r\n");

        assert_eq!(edited, Ok(CommentEdited::Unchanged));
        assert_eq!(comments.comments(), before);
    }

    #[test]
    fn a_text_equal_to_another_comment_of_theirs_in_the_same_place_is_saved() {
        let comments = anas_comment().with_comment_by(&ana(), PROBLEM, None, Shown);
        save(&site(), &comments, 2, "Otro").unwrap();

        let edited = save(&site(), &comments, 2, STORED);

        assert_eq!(edited, Ok(CommentEdited::Saved));
    }

    #[test]
    fn a_member_on_an_older_privacy_notice_is_refused_before_anything_else() {
        let request = EditCommentRequest {
            member: &ana(),
            consent_version: IN_FORCE + 1,
            number: 99,
            text: "",
        };

        let refused = block_on(edit_comment(
            &blocked_ana(),
            &anas_comment(),
            request,
            later(),
        ));

        assert_eq!(refused, Err(EditCommentError::ConsentNotCurrent));
    }

    #[test]
    fn a_blocked_member_is_refused_before_the_comment_is_looked_for() {
        let comments = anas_comment();

        for number in [1, 99] {
            let refused = save(&blocked_ana(), &comments, number, "");

            assert_eq!(refused, Err(EditCommentError::Blocked));
        }
    }

    #[test]
    fn a_comment_that_is_not_theirs_is_no_comment_whatever_hides_it() {
        let comments = InMemoryComments::default()
            .with_post(PROBLEM)
            .with_hidden_post(SOLUTION)
            .with_comment_by(&beto(), PROBLEM, None, Shown)
            .with_comment_by(&beto(), PROBLEM, None, Hidden)
            .with_comment_by(&beto(), SOLUTION, None, Shown)
            .with_comment(PROBLEM, None, Placeholder);

        for number in [1, 2, 3, 4, 99] {
            assert_refused(&comments, number, EditCommentError::NoComment);
        }
    }

    #[test]
    fn a_hidden_comment_and_one_under_a_hidden_post_are_refused_before_the_text() {
        let comments = InMemoryComments::default()
            .with_post(PROBLEM)
            .with_hidden_post(SOLUTION)
            .with_comment_by(&ana(), PROBLEM, None, Hidden)
            .with_comment_by(&ana(), SOLUTION, None, Shown)
            .with_comment_by(&ana(), SOLUTION, None, Hidden);

        assert_refused(&comments, 1, EditCommentError::Hidden);
        assert_refused(&comments, 2, EditCommentError::HiddenPost);
        assert_refused(&comments, 3, EditCommentError::HiddenPost);
    }

    #[test]
    fn a_reply_in_view_under_a_hidden_comment_is_edited() {
        let comments = InMemoryComments::default()
            .with_post(PROBLEM)
            .with_comment(PROBLEM, None, Hidden)
            .with_comment_by(&ana(), PROBLEM, Some(1), Shown);

        assert_eq!(
            save(&site(), &comments, 2, "Otro"),
            Ok(CommentEdited::Saved)
        );
    }

    #[test]
    fn a_broken_rule_of_the_text_is_refused_and_leaves_what_was_stored() {
        let comments = anas_comment();
        let before = comments.comments();
        let long = "a".repeat(2_001);

        for (text, error) in [
            (" \n ", CommentTextError::Blank),
            (long.as_str(), CommentTextError::TooLong),
        ] {
            let refused = save(&site(), &comments, 1, text);

            assert_eq!(refused, Err(EditCommentError::Text(error)));
        }
        assert_eq!(comments.comments(), before);
    }

    #[test]
    fn a_member_who_left_meanwhile_and_a_storage_that_fails_are_told_apart() {
        let departed = anas_comment().without_member(ana().id());
        let failing = anas_comment();
        failing.fail();

        assert_eq!(
            save(&site(), &departed, 1, "Otro"),
            Err(EditCommentError::NoMember)
        );
        assert_eq!(
            save(&site(), &failing, 1, "Otro"),
            Err(EditCommentError::Repository(RepositoryError))
        );
    }
}
