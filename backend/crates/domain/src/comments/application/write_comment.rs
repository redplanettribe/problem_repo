use time::OffsetDateTime;
use uuid::Uuid;

use super::ports::{CommentRepository, NewComment, NotWritten, SentTo, WrittenComment};
use crate::comments::{CommentText, CommentTextError};
use crate::members::Member;
use crate::members::application::{MemberRepository, RepositoryError, may_write};

/// A **Member** sending the form that writes a **Comment** or a **Reply**.
#[derive(Debug, Clone, Copy)]
pub struct WriteCommentRequest<'a> {
    /// The **Member** who writes it, logged in.
    pub member: &'a Member,
    /// The version of the **Privacy notice** in force.
    pub consent_version: u32,
    /// The id the new **Comment** takes, issued by the caller.
    pub id: Uuid,
    /// The **Post** it is written under, or the **Comment** it answers.
    pub sent_to: SentTo,
    /// The text, as typed.
    pub text: &'a str,
}

/// Why a **Comment** was not written. Nothing was stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum WriteCommentError {
    /// The **Member's** consent is to an older **Privacy notice**, which they must accept again
    /// first (ADR 0014).
    #[error("the Member's consent is to an older Privacy notice")]
    ConsentNotCurrent,
    /// The **Member** is **Blocked** (ADR 0020).
    #[error("the Member is Blocked")]
    Blocked,
    /// What was typed breaks a rule of the text.
    #[error(transparent)]
    Text(#[from] CommentTextError),
    /// The **Post** or the **Comment** answered does not take it.
    #[error(transparent)]
    NotWritten(#[from] NotWritten),
    /// Storage failed.
    #[error(transparent)]
    Repository(#[from] RepositoryError),
}

/// A **Member** writes a **Comment** under a **Post** of either kind, or a **Reply**, at `now`
/// (spec #480), which appears on the site at once. This is the one way a **Comment** is written.
///
/// The checks run in this order, and the first that fails answers: the **Member's** consent is to
/// the **Privacy notice** in force; they may write, as [`may_write`] answers; the text keeps its
/// rules, once cleaned; and the **Post**, then the **Comment** answered, are there and take one
/// more, as [`CommentRepository::write`] judges them. How old the **Post** is does not count: no
/// thread closes with time.
///
/// # Errors
///
/// [`WriteCommentError`], naming the first check that failed, or that storage failed.
pub async fn write_comment<M: MemberRepository, C: CommentRepository>(
    members: &M,
    comments: &C,
    request: WriteCommentRequest<'_>,
    now: OffsetDateTime,
) -> Result<WrittenComment, WriteCommentError> {
    let member = request.member;
    if !member.consent_is_current(request.consent_version) {
        return Err(WriteCommentError::ConsentNotCurrent);
    }
    if !may_write(members, member.id(), now).await? {
        return Err(WriteCommentError::Blocked);
    }
    let comment = NewComment {
        id: request.id,
        text: CommentText::new(request.text)?,
        written_at: now,
    };
    let written = comments
        .write(&comment, request.sent_to, member.id())
        .await??;
    Ok(written)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use pollster::block_on;

    use super::super::fakes::{InMemoryComments, KeptComment};
    use super::super::ports::ReplyPlace;
    use super::*;
    use crate::comments::CommentState::{Hidden, Placeholder, Shown};
    use crate::comments::REPLIES_PER_COMMENT_MAX;
    use crate::members::Block;
    use crate::members::application::fakes::{InMemoryMembers, NOW, address, member};
    use crate::problems::PostNumber;
    use crate::reports::ReportReason;

    /// The version of the **Privacy notice** the fake Members consented to.
    const IN_FORCE: u32 = 1;
    const TEXT: &str = "A mí también me pasa.";
    const PROBLEM: PostNumber = PostNumber::problem(1);
    /// Numbered as the **Problem** is, since each kind counts by itself.
    const SOLUTION: PostNumber = PostNumber::solution(1);

    fn ana() -> Member {
        member(1, "ana")
    }

    fn site() -> InMemoryMembers {
        InMemoryMembers::default().with_login(&address("ana"), &ana())
    }

    fn blocked_ana() -> InMemoryMembers {
        let block = Block::new(ReportReason::SpamOrAdvertising, None, NOW).unwrap();
        site().with_block(&address("ana"), block)
    }

    /// A **Problem** and a **Solution**, with no **Comments**.
    fn posts() -> InMemoryComments {
        InMemoryComments::default()
            .with_post(PROBLEM)
            .with_post(SOLUTION)
    }

    /// Ana writing [`TEXT`] to `sent_to`.
    fn request(ana: &Member, sent_to: SentTo) -> WriteCommentRequest<'_> {
        WriteCommentRequest {
            member: ana,
            consent_version: IN_FORCE,
            id: Uuid::from_u128(7),
            sent_to,
            text: TEXT,
        }
    }

    /// Ana, who may write, sends [`TEXT`] to `sent_to`.
    fn write(
        comments: &InMemoryComments,
        sent_to: SentTo,
    ) -> Result<WrittenComment, WriteCommentError> {
        block_on(write_comment(
            &site(),
            comments,
            request(&ana(), sent_to),
            NOW,
        ))
    }

    /// Asserts that a **Reply** sent to `number` is refused as `refusal` and nothing is stored.
    fn assert_reply_refused(comments: &InMemoryComments, number: i64, refusal: NotWritten) {
        let before = comments.comments();

        let refused = write(comments, SentTo::Comment(number));

        assert_eq!(refused, Err(WriteCommentError::NotWritten(refusal)));
        assert_eq!(comments.comments(), before);
    }

    #[test]
    fn a_comment_is_written_directly_under_a_post_of_either_kind() {
        for post in [PROBLEM, SOLUTION] {
            let comments = posts();

            let written = write(&comments, SentTo::Post(post));

            assert_eq!(
                written,
                Ok(WrittenComment {
                    number: 1,
                    post,
                    reply: None
                })
            );
            let stored = NewComment {
                id: Uuid::from_u128(7),
                text: CommentText::new(TEXT).unwrap(),
                written_at: NOW,
            };
            assert_eq!(
                comments.comments(),
                [KeptComment {
                    number: 1,
                    post,
                    hangs_under: None,
                    written: Some((stored, ana().id())),
                    state: Shown,
                }]
            );
        }
    }

    #[test]
    fn the_text_is_stored_cleaned() {
        let ana = ana();
        let comments = posts();
        let typed = WriteCommentRequest {
            text: "  Funciona.\r\n\r\n\r\n\r\nGracias. ",
            ..request(&ana, SentTo::Post(PROBLEM))
        };

        block_on(write_comment(&site(), &comments, typed, NOW)).unwrap();

        let (stored, _) = comments.comments()[0].written.clone().unwrap();
        assert_eq!(stored.text.as_str(), "Funciona.\n\nGracias.");
    }

    #[test]
    fn a_reply_hangs_under_the_comment_it_answers_on_that_comments_post() {
        for post in [PROBLEM, SOLUTION] {
            let comments = posts().with_comment(post, None, Shown);

            let written = write(&comments, SentTo::Comment(1));

            assert_eq!(
                written,
                Ok(WrittenComment {
                    number: 2,
                    post,
                    reply: Some(ReplyPlace {
                        hangs_under: 1,
                        sent_to: 1
                    })
                })
            );
            assert_eq!(comments.comments()[1].hangs_under, Some(1));
        }
    }

    #[test]
    fn a_reply_to_a_reply_hangs_under_the_comment_and_says_which_it_was_sent_to() {
        let comments =
            posts()
                .with_comment(PROBLEM, None, Shown)
                .with_comment(PROBLEM, Some(1), Shown);

        let written = write(&comments, SentTo::Comment(2)).unwrap();

        assert_eq!(
            written.reply,
            Some(ReplyPlace {
                hangs_under: 1,
                sent_to: 2
            })
        );
        assert_eq!(comments.comments()[2].hangs_under, Some(1));
    }

    #[test]
    fn a_member_on_an_older_privacy_notice_is_refused_before_anything_else() {
        let ana = ana();
        let comments = InMemoryComments::default();
        let typed = WriteCommentRequest {
            consent_version: IN_FORCE + 1,
            text: "",
            ..request(&ana, SentTo::Post(PROBLEM))
        };

        let refused = block_on(write_comment(&blocked_ana(), &comments, typed, NOW));

        assert_eq!(refused, Err(WriteCommentError::ConsentNotCurrent));
    }

    #[test]
    fn a_blocked_member_is_refused_before_the_text_is_judged() {
        let ana = ana();
        let comments = InMemoryComments::default();
        let typed = WriteCommentRequest {
            text: "",
            ..request(&ana, SentTo::Post(PROBLEM))
        };

        let refused = block_on(write_comment(&blocked_ana(), &comments, typed, NOW));

        assert_eq!(refused, Err(WriteCommentError::Blocked));
    }

    #[test]
    fn a_broken_rule_of_the_text_is_refused_before_the_post_is_looked_for() {
        let ana = ana();
        let long = "a".repeat(2_001);
        for (text, error) in [
            (" \n ", CommentTextError::Blank),
            (long.as_str(), CommentTextError::TooLong),
        ] {
            let comments = InMemoryComments::default();
            let typed = WriteCommentRequest {
                text,
                ..request(&ana, SentTo::Post(PROBLEM))
            };

            let refused = block_on(write_comment(&site(), &comments, typed, NOW));

            assert_eq!(refused, Err(WriteCommentError::Text(error)));
        }
    }

    #[test]
    fn a_post_that_is_not_there_or_is_hidden_takes_no_comment() {
        let comments = InMemoryComments::default().with_hidden_post(SOLUTION);

        let not_there = write(&comments, SentTo::Post(PROBLEM));
        let hidden = write(&comments, SentTo::Post(SOLUTION));

        assert_eq!(
            not_there,
            Err(WriteCommentError::NotWritten(NotWritten::NoPost))
        );
        assert_eq!(
            hidden,
            Err(WriteCommentError::NotWritten(NotWritten::HiddenPost))
        );
        assert_eq!(comments.comments(), []);
    }

    #[test]
    fn a_hidden_post_is_told_before_what_is_wrong_with_the_comment_answered() {
        let comments = InMemoryComments::default()
            .with_hidden_post(PROBLEM)
            .with_comment(PROBLEM, None, Hidden);

        assert_reply_refused(&comments, 1, NotWritten::HiddenPost);
    }

    #[test]
    fn a_number_no_comment_has_takes_no_reply() {
        assert_reply_refused(&posts(), 1, NotWritten::NoComment);
    }

    #[test]
    fn nobody_replies_under_a_hidden_comment_not_even_to_a_reply_in_view() {
        let comments =
            posts()
                .with_comment(PROBLEM, None, Hidden)
                .with_comment(PROBLEM, Some(1), Shown);

        assert_reply_refused(&comments, 1, NotWritten::HiddenComment);
        assert_reply_refused(&comments, 2, NotWritten::HiddenComment);
    }

    #[test]
    fn a_hidden_reply_takes_no_reply() {
        let comments =
            posts()
                .with_comment(PROBLEM, None, Shown)
                .with_comment(PROBLEM, Some(1), Hidden);

        assert_reply_refused(&comments, 2, NotWritten::HiddenComment);
    }

    #[test]
    fn under_a_placeholder_a_reply_answers_one_that_remains_and_never_the_placeholder() {
        let comments = posts()
            .with_comment(PROBLEM, None, Placeholder)
            .with_comment(PROBLEM, Some(1), Shown);

        assert_reply_refused(&comments, 1, NotWritten::NoComment);
        let written = write(&comments, SentTo::Comment(2)).unwrap();

        assert_eq!(
            written.reply,
            Some(ReplyPlace {
                hangs_under: 1,
                sent_to: 2
            })
        );
    }

    #[test]
    fn the_hundredth_reply_is_written_and_the_next_refused_with_hidden_ones_counted() {
        assert_eq!(REPLIES_PER_COMMENT_MAX, 100);
        let mut comments =
            posts()
                .with_comment(PROBLEM, None, Shown)
                .with_comment(PROBLEM, Some(1), Shown);
        for _ in 0..98 {
            comments = comments.with_comment(PROBLEM, Some(1), Hidden);
        }

        let hundredth = write(&comments, SentTo::Comment(1));

        assert!(hundredth.is_ok(), "{hundredth:?}");
        assert_reply_refused(&comments, 1, NotWritten::Full);
        // A Reply to a Reply hangs under the same Comment, so it counts there too.
        assert_reply_refused(&comments, 2, NotWritten::Full);
    }

    #[test]
    fn the_cap_is_each_comments_own_and_the_post_still_takes_comments() {
        let mut comments = posts()
            .with_comment(PROBLEM, None, Shown)
            .with_comment(PROBLEM, None, Shown);
        for _ in 0..100 {
            comments = comments.with_comment(PROBLEM, Some(1), Shown);
        }

        assert!(write(&comments, SentTo::Comment(2)).is_ok());
        assert!(write(&comments, SentTo::Post(PROBLEM)).is_ok());
    }

    #[test]
    fn a_member_who_left_the_site_meanwhile_writes_nothing() {
        let comments = posts().without_member(ana().id());

        let refused = write(&comments, SentTo::Post(PROBLEM));

        assert_eq!(
            refused,
            Err(WriteCommentError::NotWritten(NotWritten::NoMember))
        );
    }

    #[test]
    fn a_storage_that_fails_is_told_apart_from_a_refusal() {
        let comments = posts();
        comments.fail();

        let failed = write(&comments, SentTo::Post(PROBLEM));

        assert_eq!(failed, Err(WriteCommentError::Repository(RepositoryError)));
    }
}
